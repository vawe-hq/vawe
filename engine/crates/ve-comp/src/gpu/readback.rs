//! Submitting a drawn frame, reading its pixels back, and drawing it again when vello ran out of room.

use super::{GpuCompositor, words};
use crate::CompError;
use std::rc::Rc;
use ve_encode::{Frame, PixelFormat};
use ve_paint::DisplayList;
use vello::low_level::vello_encoding::BumpAllocators;
use wgpu::Buffer;

/// What one frame is drawn from, kept until its pixels are read: a frame vello had no room for is drawn again.
pub(super) enum Drawing {
    Sharp(Rc<DisplayList>),
    Blurred(Vec<Rc<DisplayList>>),
}

type Mapped = std::sync::mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>;

/// A frame whose resolve and copy are submitted; `collect` waits for its submission only, not for later ones.
pub(super) struct InFlight {
    drawing: Drawing,
    buffer: Buffer,
    size: (u32, u32),
    submission: wgpu::SubmissionIndex,
    mapped: Mapped,
    /// One `BumpAllocators` per vello render of the frame.
    reports: Vec<(Buffer, Mapped)>,
}

fn map(buffer: &Buffer) -> Mapped {
    let (tx, mapped) = std::sync::mpsc::channel();
    buffer.slice(..).map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    mapped
}

/// The bytes of a buffer whose submission is done.
fn read<T>(buffer: &Buffer, mapped: &Mapped, take: impl FnOnce(&[u8]) -> T) -> Result<T, CompError> {
    let render = |e: &dyn std::fmt::Display| CompError::Render(e.to_string());
    mapped.recv().map_err(|e| render(&e))?.map_err(|e| render(&e))?;
    let taken = take(&buffer.slice(..).get_mapped_range().map_err(|e| render(&e))?);
    buffer.unmap();
    Ok(taken)
}

/// Each render of a frame can find the next stage short of room, and vello has five stages that allocate.
const MAX_REDRAWS: usize = 8;

/// Frames that may be in flight at once: one mapping while the next renders.
pub(super) const MAX_IN_FLIGHT: usize = 2;

impl GpuCompositor {
    fn resolve_and_submit(&mut self, drawing: Drawing) -> Result<(), CompError> {
        let from_accum = matches!(drawing, Drawing::Blurred(_));
        if self.in_flight.len() >= MAX_IN_FLIGHT {
            return Err(CompError::Render(format!("{MAX_IN_FLIGHT} frames are in flight: collect one first")));
        }
        let t = self.targets.as_mut().ok_or_else(|| CompError::Render("render targets were not created".into()))?;
        let (w, h) = (t.width, t.height);
        self.queue.write_buffer(&t.resolve_uniform, 0, &words(&[w, h, t.accum_count.max(1), 0]));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(if from_accum { &self.pipes.resolve_acc } else { &self.pipes.resolve_tex });
            cp.set_bind_group(0, &t.resolve_group, &[]);
            cp.dispatch_workgroups(w.div_ceil(8), h.div_ceil(8), 1);
        }
        let buffer = t.readback[t.next_readback].clone();
        t.next_readback = (t.next_readback + 1) % MAX_IN_FLIGHT;
        enc.copy_buffer_to_buffer(&t.out, 0, &buffer, 0, w as u64 * h as u64 * 4);
        let submission = self.queue.submit([enc.finish()]);
        let mapped = map(&buffer);
        let reports = self.renderer.take_reports().into_iter().map(|b| {
            let mapped = map(&b);
            (b, mapped)
        });
        self.in_flight.push_back(InFlight { drawing, size: (w, h), submission, mapped, reports: reports.collect(), buffer });
        Ok(())
    }

    fn nothing_in_flight(&self) -> Result<(), CompError> {
        match self.in_flight.len() {
            0 => Ok(()),
            n => Err(CompError::Render(format!("{n} submitted frames were not collected"))),
        }
    }

    /// Waits for the oldest submitted frame and copies it into `out`.
    pub fn collect(&mut self, out: &mut Frame) -> Result<(), CompError> {
        for _ in 0..MAX_REDRAWS {
            let f = self.in_flight.pop_front().ok_or_else(|| CompError::Render("no frame was submitted".into()))?;
            self.wait(&f)?;
            let overflowed = self.overflowed(&f)?;
            let Some(used) = overflowed else {
                (out.width, out.height, out.format) = (f.size.0, f.size.1, PixelFormat::Rgba8);
                return read(&f.buffer, &f.mapped, |bytes| {
                    out.data.resize(bytes.len(), 0);
                    out.data.copy_from_slice(bytes);
                });
            };
            self.grow(&used)?;
            self.redraw(f)?;
        }
        Err(CompError::Render(format!("the GPU ran out of room {MAX_REDRAWS} times for one frame")))
    }

    fn wait(&self, f: &InFlight) -> Result<(), CompError> {
        let wait = wgpu::PollType::Wait { submission_index: Some(f.submission.clone()), timeout: None };
        self.device.poll(wait).map(|_| ()).map_err(|e| CompError::Render(e.to_string()))
    }

    /// The most that the renders of `f` asked for, when one of them failed and drew nothing.
    fn overflowed(&self, f: &InFlight) -> Result<Option<BumpAllocators>, CompError> {
        let mut most = BumpAllocators::default();
        for (buffer, mapped) in &f.reports {
            let b: BumpAllocators = read(buffer, mapped, BumpAllocators::from_bytes)?;
            most.failed |= b.failed;
            most.binning = most.binning.max(b.binning);
            most.ptcl = most.ptcl.max(b.ptcl);
            most.tile = most.tile.max(b.tile);
            most.seg_counts = most.seg_counts.max(b.seg_counts);
            most.segments = most.segments.max(b.segments);
            most.blend = most.blend.max(b.blend);
            most.lines = most.lines.max(b.lines);
        }
        Ok((most.failed != 0).then_some(most))
    }

    fn grow(&mut self, used: &BumpAllocators) -> Result<(), CompError> {
        let limits = self.device.limits();
        let most = limits.max_storage_buffer_binding_size.min(limits.max_buffer_size);
        self.renderer.work_sizes =
            self.renderer.work_sizes.grown(used, most).ok_or_else(|| CompError::Render(format!("the frame is too complex for this GPU: {used:?}")))?;
        Ok(())
    }

    /// Draws `first` and every later frame in flight again: a later frame can sample a filter result that `first` failed to draw.
    fn redraw(&mut self, first: InFlight) -> Result<(), CompError> {
        let mut again = vec![first];
        again.extend(std::mem::take(&mut self.in_flight));
        for f in &again {
            self.wait(f)?;
            f.buffer.unmap();
        }
        self.passes.values_mut().for_each(|p| p.drawn = None);
        self.warps.values_mut().for_each(|w| (w.drawn_scene, w.warped) = (None, None));
        for f in again {
            match f.drawing {
                Drawing::Sharp(list) => self.submit_frame(&list)?,
                Drawing::Blurred(lists) => {
                    self.begin_accumulation();
                    lists.iter().try_for_each(|l| self.add_subframe(l))?;
                    self.submit_accumulation()?;
                }
            }
        }
        Ok(())
    }

    /// Draws one frame, no motion blur, and submits its readback; `collect` returns it.
    pub fn submit_frame(&mut self, list: &Rc<DisplayList>) -> Result<(), CompError> {
        self.draw(list)?;
        self.resolve_and_submit(Drawing::Sharp(list.clone()))
    }

    /// Submits the readback of the subframes added since `begin_accumulation`; `collect` returns their mean.
    pub fn submit_accumulation(&mut self) -> Result<(), CompError> {
        let lists = std::mem::take(&mut self.subframes);
        self.resolve_and_submit(Drawing::Blurred(lists))
    }

    /// One frame, no motion blur. `out` is reused when it already has the right size.
    pub fn render_into(&mut self, list: &DisplayList, out: &mut Frame) -> Result<(), CompError> {
        self.nothing_in_flight()?;
        let t = std::time::Instant::now();
        self.submit_frame(&Rc::new(list.clone()))?;
        let drawn = t.elapsed();
        self.collect(out)?;
        self.last_split = (drawn, t.elapsed() - drawn);
        Ok(())
    }

    pub fn begin_accumulation(&mut self) {
        self.subframes.clear();
        if let Some(t) = self.targets.as_mut() {
            t.accum_count = 0;
        }
    }

    /// Renders one subframe and adds its 8-bit straight pixels to the running integer sum. Nothing waits for the GPU.
    pub fn add_subframe(&mut self, list: &Rc<DisplayList>) -> Result<(), CompError> {
        self.draw(list)?;
        self.subframes.push(list.clone());
        self.ensure_accum();
        let t = self.targets.as_mut().ok_or_else(|| CompError::Render("render targets were not created".into()))?;
        let first = (t.accum_count == 0) as u32;
        self.queue.write_buffer(&t.resolve_uniform, 0, &words(&[t.width, t.height, 0, first]));
        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut cp = enc.begin_compute_pass(&Default::default());
            cp.set_pipeline(&self.pipes.accumulate);
            cp.set_bind_group(0, &t.resolve_group, &[]);
            cp.dispatch_workgroups(t.width.div_ceil(8), t.height.div_ceil(8), 1);
        }
        self.queue.submit([enc.finish()]);
        t.accum_count += 1;
        Ok(())
    }

    /// The rounded mean of the subframes added since `begin_accumulation`, byte for byte `ve_comp::accumulate` of their frames.
    pub fn finish_accumulation(&mut self, out: &mut Frame) -> Result<(), CompError> {
        self.nothing_in_flight()?;
        let t = std::time::Instant::now();
        self.submit_accumulation()?;
        self.collect(out)?;
        self.last_split = (std::time::Duration::ZERO, t.elapsed());
        Ok(())
    }

    /// Motion blur: the mean of the subframes, read back once.
    pub fn render_blurred(&mut self, subframes: &[DisplayList], out: &mut Frame) -> Result<(), CompError> {
        if subframes.len() <= 1 {
            return match subframes.first() {
                Some(l) => self.render_into(l, out),
                None => Err(CompError::Render("no subframes".into())),
            };
        }
        self.begin_accumulation();
        for l in subframes {
            self.add_subframe(&Rc::new(l.clone()))?;
        }
        self.finish_accumulation(out)
    }
}
