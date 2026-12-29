//! Frame sinks that wrap or replace the encoder.

use std::path::Path;
use std::time::Instant;

use ve_encode::{Frame, FrameSink};

use crate::exit::CliError;
use crate::meta::fnv1a;

/// Tells whoever runs the render how far it is, at most five times a second.
pub struct ProgressSink {
    inner: Box<dyn FrameSink>,
    done: u64,
    frames: u64,
    told: Instant,
}

impl ProgressSink {
    pub fn new(inner: Box<dyn FrameSink>, frames: u64) -> ProgressSink {
        ProgressSink { inner, done: 0, frames, told: Instant::now() }
    }
}

impl FrameSink for ProgressSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), ve_encode::EncodeError> {
        self.inner.write_frame(frame)?;
        self.done += 1;
        if self.done == self.frames || self.told.elapsed().as_millis() >= 200 {
            self.told = Instant::now();
            eprintln!("progress {} {}", self.done, self.frames);
        }
        Ok(())
    }

    fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
        self.inner.finish()
    }

    fn abort(&mut self) {
        self.inner.abort();
    }
}

/// One line per frame: index and the fnv1a hash of its bytes.
pub struct HashSink {
    file: std::io::BufWriter<std::fs::File>,
    index: u64,
}

impl HashSink {
    pub fn create(path: &Path) -> Result<HashSink, CliError> {
        let file = std::fs::File::create(path).map_err(|e| CliError::io(path, &e))?;
        Ok(HashSink { file: std::io::BufWriter::new(file), index: 0 })
    }
}

impl FrameSink for HashSink {
    fn write_frame(&mut self, frame: &Frame) -> Result<(), ve_encode::EncodeError> {
        use std::io::Write;
        writeln!(self.file, "{} {:016x}", self.index, fnv1a(&frame.data))?;
        self.index += 1;
        Ok(())
    }

    fn finish(&mut self) -> Result<ve_encode::EncodeSummary, ve_encode::EncodeError> {
        use std::io::Write;
        self.file.flush()?;
        Ok(Default::default())
    }
}
