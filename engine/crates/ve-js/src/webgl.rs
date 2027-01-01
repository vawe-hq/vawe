//! WebGL 1 and 2 for page scripts: each canvas gets an ANGLE context (OpenGL ES on Metal, the layer Chrome runs WebGL
//! on) created in WebGL compatibility mode, so ANGLE validates and translates the page's GLSL as it does for Chrome.
//! ANGLE is loaded at run time (`VE_ANGLE_DIR`, the binary's folder, `~/.cache/vawe-engine/angle`); see
//! docs/webgl-approach.md. `js/webgl.js` holds the WebGL objects and calls these ops.

use crate::state::{CanvasFrame, PageState};
use deno_core::{OpState, op2};
use deno_error::JsErrorBox;
use libloading::Library;
use std::cell::Cell;
use std::ffi::{CStr, CString, c_char, c_void};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use ve_dom::NodeId;

type Ptr = *const c_void;
type MutPtr = *mut c_void;

/// Converts one f64 argument from JS into the GL parameter type.
trait Arg {
    fn from_f64(v: f64) -> Self;
}
impl Arg for u32 {
    fn from_f64(v: f64) -> u32 {
        v as i64 as u32
    }
}
impl Arg for i32 {
    fn from_f64(v: f64) -> i32 {
        v as i64 as i32
    }
}
impl Arg for f32 {
    fn from_f64(v: f64) -> f32 {
        v as f32
    }
}
impl Arg for u8 {
    fn from_f64(v: f64) -> u8 {
        u8::from(v != 0.0)
    }
}
impl Arg for isize {
    fn from_f64(v: f64) -> isize {
        v as isize
    }
}
impl Arg for Ptr {
    fn from_f64(v: f64) -> Ptr {
        v as usize as Ptr
    }
}

trait Ret {
    fn to_f64(self) -> f64;
}
impl Ret for () {
    fn to_f64(self) -> f64 {
        0.0
    }
}
impl Ret for u32 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}
impl Ret for i32 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}
impl Ret for u8 {
    fn to_f64(self) -> f64 {
        self as f64
    }
}

/// The data pointer of a call that takes one, from the bytes JS passed.
trait DataPtr {
    fn from_raw(p: *mut u8) -> Self;
}
impl DataPtr for Ptr {
    fn from_raw(p: *mut u8) -> Ptr {
        p as Ptr
    }
}
impl DataPtr for MutPtr {
    fn from_raw(p: *mut u8) -> MutPtr {
        p as MutPtr
    }
}
impl DataPtr for *const f32 {
    fn from_raw(p: *mut u8) -> *const f32 {
        p as *const f32
    }
}
impl DataPtr for *const i32 {
    fn from_raw(p: *mut u8) -> *const i32 {
        p as *const i32
    }
}
impl DataPtr for *const u32 {
    fn from_raw(p: *mut u8) -> *const u32 {
        p as *const u32
    }
}

macro_rules! gl_api {
    (
        scalar { $( $s:ident ( $($st:ty),* ) $(-> $sr:ty)? ; )* }
        data { $( $d:ident ( $($dt:ty),* ; $dp:ty $(; $($da:ty),*)? ) $(-> $dr:ty)? ; )* }
        other { $( $o:ident ( $($ot:ty),* ) $(-> $or:ty)? ; )* }
    ) => {
        #[allow(non_snake_case)]
        struct Gl {
            $( $s: unsafe extern "system" fn($($st),*) $(-> $sr)?, )*
            $( $d: unsafe extern "system" fn($($dt,)* $dp $($(, $da)*)?) $(-> $dr)?, )*
            $( $o: unsafe extern "system" fn($($ot),*) $(-> $or)?, )*
        }

        impl Gl {
            fn load(lib: &Library) -> Result<Gl, String> {
                // SAFETY: each symbol is the GLES entry point of that name, typed as the Khronos headers declare it.
                unsafe {
                    Ok(Gl {
                        $( $s: *lib.get(concat!("gl", stringify!($s), "\0").as_bytes()).map_err(|e| format!("gl{}: {e}", stringify!($s)))?, )*
                        $( $d: *lib.get(concat!("gl", stringify!($d), "\0").as_bytes()).map_err(|e| format!("gl{}: {e}", stringify!($d)))?, )*
                        $( $o: *lib.get(concat!("gl", stringify!($o), "\0").as_bytes()).map_err(|e| format!("gl{}: {e}", stringify!($o)))?, )*
                    })
                }
            }
        }

        const SCALAR_NAMES: &[&str] = &[$(stringify!($s)),*];
        const DATA_NAMES: &[&str] = &[$(stringify!($d)),*];

        #[allow(unused_mut, unused_variables, unused_assignments)]
        fn call_scalar(gl: &Gl, index: u32, a: [f64; 10]) -> Option<f64> {
            let mut i = 0u32;
            $(
                if index == i {
                    let mut it = a.into_iter();
                    // SAFETY: scalar arguments only; GL validates the values.
                    let r = unsafe { (gl.$s)($(<$st as Arg>::from_f64(it.next().unwrap_or(0.0))),*) };
                    return Some(Ret::to_f64(r));
                }
                i += 1;
            )*
            None
        }

        /// Calls data function `index` with the scalar arguments `a` and the pointer `p`. The caller checked that
        /// `p` holds as many bytes as the call reads or writes.
        #[allow(unused_mut, unused_variables, unused_assignments)]
        unsafe fn call_data(gl: &Gl, index: u32, a: [f64; 10], p: *mut u8) -> Option<f64> {
            let mut i = 0u32;
            $(
                if index == i {
                    let mut it = a.into_iter();
                    // SAFETY: the caller sized `p` for this call.
                    let r = unsafe { (gl.$d)($(<$dt as Arg>::from_f64(it.next().unwrap_or(0.0)),)* <$dp as DataPtr>::from_raw(p) $($(, <$da as Arg>::from_f64(it.next().unwrap_or(0.0)))*)?) };
                    return Some(Ret::to_f64(r));
                }
                i += 1;
            )*
            None
        }
    };
}

gl_api! {
    scalar {
        ActiveTexture(u32);
        AttachShader(u32, u32);
        BindBuffer(u32, u32);
        BindBufferBase(u32, u32, u32);
        BindBufferRange(u32, u32, u32, isize, isize);
        BindFramebuffer(u32, u32);
        BindRenderbuffer(u32, u32);
        BindSampler(u32, u32);
        BindTexture(u32, u32);
        BindVertexArray(u32);
        BindVertexArrayOES(u32);
        BlendColor(f32, f32, f32, f32);
        BlendEquation(u32);
        BlendEquationSeparate(u32, u32);
        BlendFunc(u32, u32);
        BlendFuncSeparate(u32, u32, u32, u32);
        BlitFramebuffer(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32);
        CheckFramebufferStatus(u32) -> u32;
        Clear(u32);
        ClearBufferfi(u32, i32, f32, i32);
        ClearColor(f32, f32, f32, f32);
        ClearDepthf(f32);
        ClearStencil(i32);
        ColorMask(u8, u8, u8, u8);
        CompileShader(u32);
        CopyBufferSubData(u32, u32, isize, isize, isize);
        CopyTexImage2D(u32, i32, u32, i32, i32, i32, i32, i32);
        CopyTexSubImage2D(u32, i32, i32, i32, i32, i32, i32, i32);
        CopyTexSubImage3D(u32, i32, i32, i32, i32, i32, i32, i32, i32);
        CreateProgram() -> u32;
        CreateShader(u32) -> u32;
        CullFace(u32);
        DeleteProgram(u32);
        DeleteShader(u32);
        DepthFunc(u32);
        DepthMask(u8);
        DepthRangef(f32, f32);
        DetachShader(u32, u32);
        Disable(u32);
        DisableVertexAttribArray(u32);
        DrawArrays(u32, i32, i32);
        DrawArraysInstanced(u32, i32, i32, i32);
        DrawArraysInstancedANGLE(u32, i32, i32, i32);
        DrawElements(u32, i32, u32, Ptr);
        DrawElementsInstanced(u32, i32, u32, Ptr, i32);
        DrawElementsInstancedANGLE(u32, i32, u32, Ptr, i32);
        DrawRangeElements(u32, u32, u32, i32, u32, Ptr);
        Enable(u32);
        EnableVertexAttribArray(u32);
        Finish();
        Flush();
        FramebufferRenderbuffer(u32, u32, u32, u32);
        FramebufferTexture2D(u32, u32, u32, u32, i32);
        FramebufferTextureLayer(u32, u32, u32, i32, i32);
        FrontFace(u32);
        GenerateMipmap(u32);
        GetError() -> u32;
        Hint(u32, u32);
        IsEnabled(u32) -> u8;
        LineWidth(f32);
        LinkProgram(u32);
        PixelStorei(u32, i32);
        PolygonOffset(f32, f32);
        ReadBuffer(u32);
        RenderbufferStorage(u32, u32, i32, i32);
        RenderbufferStorageMultisample(u32, i32, u32, i32, i32);
        SampleCoverage(f32, u8);
        SamplerParameterf(u32, u32, f32);
        SamplerParameteri(u32, u32, i32);
        Scissor(i32, i32, i32, i32);
        StencilFunc(u32, i32, u32);
        StencilFuncSeparate(u32, u32, i32, u32);
        StencilMask(u32);
        StencilMaskSeparate(u32, u32);
        StencilOp(u32, u32, u32);
        StencilOpSeparate(u32, u32, u32, u32);
        TexParameterf(u32, u32, f32);
        TexParameteri(u32, u32, i32);
        TexStorage2D(u32, i32, u32, i32, i32);
        TexStorage3D(u32, i32, u32, i32, i32, i32);
        Uniform1f(i32, f32);
        Uniform2f(i32, f32, f32);
        Uniform3f(i32, f32, f32, f32);
        Uniform4f(i32, f32, f32, f32, f32);
        Uniform1i(i32, i32);
        Uniform2i(i32, i32, i32);
        Uniform3i(i32, i32, i32, i32);
        Uniform4i(i32, i32, i32, i32, i32);
        Uniform1ui(i32, u32);
        Uniform2ui(i32, u32, u32);
        Uniform3ui(i32, u32, u32, u32);
        Uniform4ui(i32, u32, u32, u32, u32);
        UniformBlockBinding(u32, u32, u32);
        UseProgram(u32);
        ValidateProgram(u32);
        VertexAttrib1f(u32, f32);
        VertexAttrib2f(u32, f32, f32);
        VertexAttrib3f(u32, f32, f32, f32);
        VertexAttrib4f(u32, f32, f32, f32, f32);
        VertexAttribI4i(u32, i32, i32, i32, i32);
        VertexAttribI4ui(u32, u32, u32, u32, u32);
        VertexAttribDivisor(u32, u32);
        VertexAttribDivisorANGLE(u32, u32);
        VertexAttribPointer(u32, i32, u32, u8, i32, Ptr);
        VertexAttribIPointer(u32, i32, u32, i32, Ptr);
        Viewport(i32, i32, i32, i32);
    }
    data {
        BufferData(u32, isize; Ptr; u32);
        BufferSubData(u32, isize, isize; Ptr);
        TexImage2D(u32, i32, i32, i32, i32, i32, u32, u32; Ptr);
        TexSubImage2D(u32, i32, i32, i32, i32, i32, u32, u32; Ptr);
        TexImage3D(u32, i32, i32, i32, i32, i32, i32, u32, u32; Ptr);
        TexSubImage3D(u32, i32, i32, i32, i32, i32, i32, i32, u32, u32; Ptr);
        CompressedTexImage2D(u32, i32, u32, i32, i32, i32, i32; Ptr);
        CompressedTexSubImage2D(u32, i32, i32, i32, i32, i32, u32, i32; Ptr);
        ReadPixels(i32, i32, i32, i32, u32, u32; MutPtr);
        Uniform1fv(i32, i32; *const f32);
        Uniform2fv(i32, i32; *const f32);
        Uniform3fv(i32, i32; *const f32);
        Uniform4fv(i32, i32; *const f32);
        Uniform1iv(i32, i32; *const i32);
        Uniform2iv(i32, i32; *const i32);
        Uniform3iv(i32, i32; *const i32);
        Uniform4iv(i32, i32; *const i32);
        Uniform1uiv(i32, i32; *const u32);
        Uniform2uiv(i32, i32; *const u32);
        Uniform3uiv(i32, i32; *const u32);
        Uniform4uiv(i32, i32; *const u32);
        UniformMatrix2fv(i32, i32, u8; *const f32);
        UniformMatrix3fv(i32, i32, u8; *const f32);
        UniformMatrix4fv(i32, i32, u8; *const f32);
        UniformMatrix2x3fv(i32, i32, u8; *const f32);
        UniformMatrix3x2fv(i32, i32, u8; *const f32);
        UniformMatrix2x4fv(i32, i32, u8; *const f32);
        UniformMatrix4x2fv(i32, i32, u8; *const f32);
        UniformMatrix3x4fv(i32, i32, u8; *const f32);
        UniformMatrix4x3fv(i32, i32, u8; *const f32);
        VertexAttrib1fv(u32; *const f32);
        VertexAttrib2fv(u32; *const f32);
        VertexAttrib3fv(u32; *const f32);
        VertexAttrib4fv(u32; *const f32);
        VertexAttribI4iv(u32; *const i32);
        VertexAttribI4uiv(u32; *const u32);
        ClearBufferfv(u32, i32; *const f32);
        ClearBufferiv(u32, i32; *const i32);
        ClearBufferuiv(u32, i32; *const u32);
        DrawBuffers(i32; *const u32);
        DrawBuffersEXT(i32; *const u32);
        InvalidateFramebuffer(u32, i32; *const u32);
    }
    other {
        GenBuffers(i32, *mut u32);
        GenTextures(i32, *mut u32);
        GenFramebuffers(i32, *mut u32);
        GenRenderbuffers(i32, *mut u32);
        GenVertexArrays(i32, *mut u32);
        GenVertexArraysOES(i32, *mut u32);
        GenSamplers(i32, *mut u32);
        DeleteBuffers(i32, *const u32);
        DeleteTextures(i32, *const u32);
        DeleteFramebuffers(i32, *const u32);
        DeleteRenderbuffers(i32, *const u32);
        DeleteVertexArrays(i32, *const u32);
        DeleteVertexArraysOES(i32, *const u32);
        DeleteSamplers(i32, *const u32);
        ShaderSource(u32, i32, *const *const c_char, *const i32);
        GetShaderInfoLog(u32, i32, *mut i32, *mut c_char);
        GetProgramInfoLog(u32, i32, *mut i32, *mut c_char);
        GetAttribLocation(u32, *const c_char) -> i32;
        GetUniformLocation(u32, *const c_char) -> i32;
        BindAttribLocation(u32, u32, *const c_char);
        GetUniformBlockIndex(u32, *const c_char) -> u32;
        GetFragDataLocation(u32, *const c_char) -> i32;
        GetActiveAttrib(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char);
        GetActiveUniform(u32, u32, i32, *mut i32, *mut i32, *mut u32, *mut c_char);
        GetIntegerv(u32, *mut i32);
        GetInteger64v(u32, *mut i64);
        GetIntegeri_v(u32, u32, *mut i32);
        GetFloatv(u32, *mut f32);
        GetBooleanv(u32, *mut u8);
        GetString(u32) -> *const c_char;
        GetShaderiv(u32, u32, *mut i32);
        GetProgramiv(u32, u32, *mut i32);
        GetShaderPrecisionFormat(u32, u32, *mut i32, *mut i32);
        GetBufferParameteriv(u32, u32, *mut i32);
        GetRenderbufferParameteriv(u32, u32, *mut i32);
        GetTexParameteriv(u32, u32, *mut i32);
        GetTexParameterfv(u32, u32, *mut f32);
        GetFramebufferAttachmentParameteriv(u32, u32, u32, *mut i32);
        GetVertexAttribiv(u32, u32, *mut i32);
        GetVertexAttribfv(u32, u32, *mut f32);
        GetActiveUniformBlockiv(u32, u32, u32, *mut i32);
        GetInternalformativ(u32, u32, u32, i32, *mut i32);
        GetUniformfv(u32, i32, *mut f32);
        GetUniformiv(u32, i32, *mut i32);
        GetUniformuiv(u32, i32, *mut u32);
        MapBufferRange(u32, isize, isize, u32) -> *mut c_void;
        UnmapBuffer(u32) -> u8;
        RequestExtensionANGLE(*const c_char);
        RenderbufferStorageMultisampleANGLE(u32, i32, u32, i32, i32);
        BlitFramebufferANGLE(i32, i32, i32, i32, i32, i32, i32, i32, u32, u32);
    }
}

#[allow(non_snake_case)]
struct Egl {
    GetPlatformDisplayEXT: unsafe extern "system" fn(u32, Ptr, *const i32) -> Ptr,
    Initialize: unsafe extern "system" fn(Ptr, *mut i32, *mut i32) -> u32,
    BindAPI: unsafe extern "system" fn(u32) -> u32,
    ChooseConfig: unsafe extern "system" fn(Ptr, *const i32, *mut Ptr, i32, *mut i32) -> u32,
    CreateContext: unsafe extern "system" fn(Ptr, Ptr, Ptr, *const i32) -> Ptr,
    DestroyContext: unsafe extern "system" fn(Ptr, Ptr) -> u32,
    MakeCurrent: unsafe extern "system" fn(Ptr, Ptr, Ptr, Ptr) -> u32,
    GetError: unsafe extern "system" fn() -> i32,
}

struct Angle {
    egl: Egl,
    gl: Gl,
    display: Ptr,
    config: Ptr,
    _libs: (Library, Library),
}

// SAFETY: the EGL display and config are process-wide handles; ANGLE serialises EGL calls internally.
unsafe impl Send for Angle {}
// SAFETY: as above; the struct is read-only after load.
unsafe impl Sync for Angle {}

static ANGLE: OnceLock<Result<Angle, String>> = OnceLock::new();
static FRAMES: AtomicU64 = AtomicU64::new(1);

const EGL_NONE: i32 = 0x3038;

/// `angle_revision` in the DEPS of the pinned Chrome (156.0.8078.80): the ANGLE whose output the Chrome refs show.
const ANGLE_REVISION: &str = "127e783de33425c27a70a3f48da9d9202d6a0745";

fn angle_dirs() -> Vec<PathBuf> {
    if let Some(d) = std::env::var_os("VE_ANGLE_DIR").filter(|v| !v.is_empty()) {
        return vec![PathBuf::from(d)];
    }
    let mut dirs = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        dirs.push(d);
    }
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push(PathBuf::from(home).join(".cache/vawe-engine/angle"));
    }
    dirs
}

fn names_revision(label: &str) -> bool {
    label.split(|c: char| !c.is_ascii_alphanumeric()).any(|word| word == ANGLE_REVISION)
}

fn lib_name(stem: &str) -> String {
    if cfg!(target_os = "macos") {
        format!("lib{stem}.dylib")
    } else if cfg!(windows) {
        format!("lib{stem}.dll")
    } else {
        format!("lib{stem}.so")
    }
}

fn load_angle() -> Result<Angle, String> {
    let dirs = angle_dirs();
    let dir = dirs
        .iter()
        .find(|d| d.join(lib_name("GLESv2")).is_file() && d.join(lib_name("EGL")).is_file())
        .ok_or_else(|| format!("no ANGLE build (libEGL and libGLESv2) in {}", dirs.iter().map(|d| d.display().to_string()).collect::<Vec<_>>().join(", ")))?;
    if !std::fs::read_to_string(dir.join("REVISION")).is_ok_and(|label| names_revision(&label)) {
        return Err(format!("the ANGLE in {} is not revision {ANGLE_REVISION} (its REVISION file is missing or names another)", dir.display()));
    }
    // SAFETY: loading ANGLE runs only its static initialisers.
    let (gles, egl_lib) = unsafe {
        let gles = Library::new(dir.join(lib_name("GLESv2"))).map_err(|e| e.to_string())?;
        let egl = Library::new(dir.join(lib_name("EGL"))).map_err(|e| e.to_string())?;
        (gles, egl)
    };
    let gl = Gl::load(&gles)?;
    // SAFETY: the symbols are EGL 1.5 entry points with these C signatures.
    let egl = unsafe {
        let get_proc: libloading::Symbol<unsafe extern "system" fn(*const c_char) -> Ptr> = egl_lib.get(b"eglGetProcAddress\0").map_err(|e| e.to_string())?;
        let platform = get_proc(c"eglGetPlatformDisplayEXT".as_ptr());
        if platform.is_null() {
            return Err("ANGLE has no eglGetPlatformDisplayEXT".into());
        }
        macro_rules! sym {
            ($name:literal) => {
                *egl_lib.get(concat!($name, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $name))?
            };
        }
        Egl {
            GetPlatformDisplayEXT: std::mem::transmute::<Ptr, unsafe extern "system" fn(u32, Ptr, *const i32) -> Ptr>(platform),
            Initialize: sym!("eglInitialize"),
            BindAPI: sym!("eglBindAPI"),
            ChooseConfig: sym!("eglChooseConfig"),
            CreateContext: sym!("eglCreateContext"),
            DestroyContext: sym!("eglDestroyContext"),
            MakeCurrent: sym!("eglMakeCurrent"),
            GetError: sym!("eglGetError"),
        }
    };
    const EGL_PLATFORM_ANGLE_ANGLE: u32 = 0x3202;
    const EGL_PLATFORM_ANGLE_TYPE_ANGLE: i32 = 0x3203;
    const EGL_PLATFORM_ANGLE_TYPE_METAL_ANGLE: i32 = 0x3489;
    let attrs = [EGL_PLATFORM_ANGLE_TYPE_ANGLE, EGL_PLATFORM_ANGLE_TYPE_METAL_ANGLE, EGL_NONE];
    // SAFETY: attribute lists end with EGL_NONE; out pointers are valid.
    unsafe {
        let display = (egl.GetPlatformDisplayEXT)(EGL_PLATFORM_ANGLE_ANGLE, std::ptr::null(), attrs.as_ptr());
        if display.is_null() {
            return Err(format!("eglGetPlatformDisplayEXT failed ({:#x})", (egl.GetError)()));
        }
        let (mut major, mut minor) = (0, 0);
        if (egl.Initialize)(display, &mut major, &mut minor) == 0 {
            return Err(format!("eglInitialize failed ({:#x})", (egl.GetError)()));
        }
        (egl.BindAPI)(0x30A0);
        let config_attrs = [0x3024, 8, 0x3023, 8, 0x3022, 8, 0x3021, 8, 0x3040, 0x40, 0x3033, 0x1, EGL_NONE];
        let (mut config, mut n) = (std::ptr::null(), 0);
        if (egl.ChooseConfig)(display, config_attrs.as_ptr(), &mut config, 1, &mut n) == 0 || n < 1 {
            return Err(format!("eglChooseConfig found no RGBA8 ES3 config ({:#x})", (egl.GetError)()));
        }
        Ok(Angle { egl, gl, display, config, _libs: (gles, egl_lib) })
    }
}

fn angle() -> Result<&'static Angle, JsErrorBox> {
    ANGLE.get_or_init(load_angle).as_ref().map_err(|e| {
        JsErrorBox::generic(format!("WebGL needs ANGLE: {e}. Build it with engine/scripts/build-angle.sh, or set VE_ANGLE_DIR to the folder of that build"))
    })
}

/// ANGLE's Metal backend draws black when contexts are current on two threads at once (measured: parallel pages read
/// back zeros), and releasing a context flushes its Metal commands (about 25 us a call). So a thread takes the GL session
/// at its first GL call of a JS turn and keeps its context current until `release` at the end of the turn, the way
/// Chrome runs all WebGL on one GPU thread.
static GL_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

thread_local! {
    static SESSION: std::cell::RefCell<Option<std::sync::MutexGuard<'static, ()>>> = const { std::cell::RefCell::new(None) };
    static CURRENT: Cell<usize> = const { Cell::new(0) };
    static USED: Cell<bool> = const { Cell::new(false) };
}

/// Whether this thread's page has made a WebGL call.
pub(crate) fn used() -> bool {
    USED.with(|u| u.get())
}

fn bind(a: &Angle, ctx: Ptr) {
    SESSION.with(|s| {
        let mut s = s.borrow_mut();
        if s.is_none() {
            *s = Some(GL_LOCK.lock().unwrap_or_else(|e| e.into_inner()));
            USED.with(|u| u.set(true));
        }
    });
    if CURRENT.with(|c| c.get()) != ctx as usize {
        // SAFETY: `ctx` is a live context of `a.display`.
        unsafe { (a.egl.MakeCurrent)(a.display, std::ptr::null(), std::ptr::null(), ctx) };
        CURRENT.with(|c| c.set(ctx as usize));
    }
}

/// Ends this thread's GL session: its context stops being current and another thread may draw.
pub(crate) fn release() {
    if SESSION.with(|s| s.borrow().is_none()) {
        return;
    }
    if let Some(Ok(a)) = ANGLE.get() {
        // SAFETY: releases this thread's current context.
        unsafe { (a.egl.MakeCurrent)(a.display, std::ptr::null(), std::ptr::null(), std::ptr::null()) };
    }
    CURRENT.with(|c| c.set(0));
    SESSION.with(|s| *s.borrow_mut() = None);
}

const FLAG_ALPHA: u32 = 1;
const FLAG_DEPTH: u32 = 2;
const FLAG_STENCIL: u32 = 4;
const FLAG_ANTIALIAS: u32 = 8;
const FLAG_PREMULTIPLIED: u32 = 16;
const FLAG_PRESERVE: u32 = 32;

/// Blink's `DrawingBuffer` asks for 4 samples, as Chrome reports `SAMPLES` 4 for an antialiased canvas on macOS.
const SAMPLES: i32 = 4;

const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
const GL_RENDERBUFFER: u32 = 0x8D41;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_DEPTH_ATTACHMENT: u32 = 0x8D00;
const GL_STENCIL_ATTACHMENT: u32 = 0x8D20;
const GL_DEPTH24_STENCIL8: u32 = 0x88F0;
const GL_DEPTH_COMPONENT16: u32 = 0x81A5;
const GL_RGBA: u32 = 0x1908;
const GL_RGB: u32 = 0x1907;
const GL_RGBA8: u32 = 0x8058;
const GL_RGB8: u32 = 0x8051;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_NEAREST: u32 = 0x2600;
const GL_SCISSOR_TEST: u32 = 0x0C11;
const GL_RASTERIZER_DISCARD: u32 = 0x8C89;

/// One WebGL canvas: its context and the framebuffer that stands for the default one.
struct GlCanvas {
    node: NodeId,
    ctx: Ptr,
    version: u32,
    flags: u32,
    width: i32,
    height: i32,
    /// The framebuffer the page draws to when it binds null.
    fb: u32,
    /// The single-sampled framebuffer the drawing buffer resolves into (equal to `fb` without antialias).
    resolve_fb: u32,
    texture: u32,
    color_rb: u32,
    depth_rb: u32,
}

#[derive(Default)]
struct GlCanvases {
    list: Vec<GlCanvas>,
    staged: Option<(u32, u32, Vec<u8>)>,
}

impl Drop for GlCanvases {
    fn drop(&mut self) {
        let Some(Ok(a)) = ANGLE.get() else { return };
        let Some(first) = self.list.first() else { return };
        bind(a, first.ctx);
        // SAFETY: no context is current while they are destroyed.
        unsafe { (a.egl.MakeCurrent)(a.display, std::ptr::null(), std::ptr::null(), std::ptr::null()) };
        CURRENT.with(|c| c.set(0));
        for c in &self.list {
            // SAFETY: each context was created on this display and is released above.
            unsafe { (a.egl.DestroyContext)(a.display, c.ctx) };
        }
        release();
    }
}

fn has(c: &GlCanvas, f: u32) -> bool {
    c.flags & f != 0
}

fn new_name(f: unsafe extern "system" fn(i32, *mut u32)) -> u32 {
    let mut id = 0;
    // SAFETY: one name is written to `id`.
    unsafe { f(1, &mut id) };
    id
}

/// A scalar integer state (GetIntegerv works in ES2 and ES3 contexts alike).
fn get_int(gl: &Gl, pname: u32) -> i32 {
    let mut v = [0i32; 4];
    // SAFETY: the states read through this helper are one value; four leave room.
    unsafe { (gl.GetIntegerv)(pname, v.as_mut_ptr()) };
    v[0]
}

impl GlCanvas {
    /// (Re)allocates the drawing buffer at the canvas size, cleared; the framebuffer names stay the same.
    fn allocate(&mut self, gl: &Gl) {
        let (w, h) = (self.width.max(1), self.height.max(1));
        let alpha = has(self, FLAG_ALPHA);
        let msaa = has(self, FLAG_ANTIALIAS);
        let es3 = self.version == 2;
        let saved_rb = get_int(gl, 0x8CA7);
        let saved_fb = get_int(gl, 0x8CA6);
        let saved_unit = get_int(gl, 0x84E0);
        // SAFETY: plain GL calls on the current context with valid names.
        unsafe {
            (gl.ActiveTexture)(0x84C0);
            let unit0 = get_int(gl, 0x8069);
            (gl.BindTexture)(GL_TEXTURE_2D, self.texture);
            let unpack = if es3 { get_int(gl, 0x88EF) } else { 0 };
            if es3 {
                (gl.BindBuffer)(0x88EC, 0);
            }
            let fmt = if alpha { GL_RGBA } else { GL_RGB };
            let ifmt = if es3 { if alpha { GL_RGBA8 } else { GL_RGB8 } } else { fmt };
            (gl.TexImage2D)(GL_TEXTURE_2D, 0, ifmt as i32, w, h, 0, fmt, GL_UNSIGNED_BYTE, std::ptr::null());
            (gl.TexParameteri)(GL_TEXTURE_2D, 0x2801, GL_NEAREST as i32);
            (gl.TexParameteri)(GL_TEXTURE_2D, 0x2800, GL_NEAREST as i32);
            (gl.TexParameteri)(GL_TEXTURE_2D, 0x2802, 0x812F);
            (gl.TexParameteri)(GL_TEXTURE_2D, 0x2803, 0x812F);
            if es3 {
                (gl.BindBuffer)(0x88EC, unpack as u32);
            }
            (gl.BindTexture)(GL_TEXTURE_2D, unit0 as u32);
            (gl.BindFramebuffer)(GL_FRAMEBUFFER, self.resolve_fb);
            (gl.FramebufferTexture2D)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, self.texture, 0);
            let storage = |samples: i32, format: u32| {
                if samples == 0 {
                    (gl.RenderbufferStorage)(GL_RENDERBUFFER, format, w, h);
                } else if es3 {
                    (gl.RenderbufferStorageMultisample)(GL_RENDERBUFFER, samples, format, w, h);
                } else {
                    (gl.RenderbufferStorageMultisampleANGLE)(GL_RENDERBUFFER, samples, format, w, h);
                }
            };
            let samples = if msaa { SAMPLES } else { 0 };
            (gl.BindFramebuffer)(GL_FRAMEBUFFER, self.fb);
            if msaa {
                (gl.BindRenderbuffer)(GL_RENDERBUFFER, self.color_rb);
                storage(samples, if alpha { GL_RGBA8 } else { GL_RGB8 });
                (gl.FramebufferRenderbuffer)(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_RENDERBUFFER, self.color_rb);
            }
            let depth = has(self, FLAG_DEPTH);
            let stencil = has(self, FLAG_STENCIL);
            if depth || stencil {
                (gl.BindRenderbuffer)(GL_RENDERBUFFER, self.depth_rb);
                if stencil || es3 {
                    storage(samples, GL_DEPTH24_STENCIL8);
                    if depth {
                        (gl.FramebufferRenderbuffer)(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, self.depth_rb);
                    }
                    if stencil {
                        (gl.FramebufferRenderbuffer)(GL_FRAMEBUFFER, GL_STENCIL_ATTACHMENT, GL_RENDERBUFFER, self.depth_rb);
                    }
                } else {
                    storage(samples, GL_DEPTH_COMPONENT16);
                    (gl.FramebufferRenderbuffer)(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, self.depth_rb);
                }
            }
            (gl.BindRenderbuffer)(GL_RENDERBUFFER, saved_rb as u32);
            (gl.ActiveTexture)(saved_unit as u32);
        }
        self.clear(gl);
        // SAFETY: restores the page's framebuffer binding.
        unsafe { (gl.BindFramebuffer)(GL_FRAMEBUFFER, if saved_fb == 0 { self.fb } else { saved_fb as u32 }) };
    }

    /// Clears the drawing buffer to transparent black (depth 1, stencil 0) and leaves the page's state as it was.
    fn clear(&self, gl: &Gl) {
        let es3 = self.version == 2;
        let mut color = [0f32; 4];
        let mut mask = [0u8; 4];
        let mut depth_value = 0f32;
        // SAFETY: the out arrays fit the queried states.
        unsafe {
            (gl.GetFloatv)(0x0C22, color.as_mut_ptr());
            (gl.GetBooleanv)(0x0C23, mask.as_mut_ptr());
            (gl.GetFloatv)(0x0B73, &mut depth_value);
        }
        let depth_mask = get_int(gl, 0x0B72);
        let stencil_front = get_int(gl, 0x0B98);
        let stencil_back = get_int(gl, 0x8CA5);
        let stencil_clear = get_int(gl, 0x0B91);
        let scissor = get_int(gl, GL_SCISSOR_TEST);
        let discard = es3 && get_int(gl, GL_RASTERIZER_DISCARD) != 0;
        let draw_fb = get_int(gl, 0x8CA6);
        // SAFETY: plain GL calls on the current context.
        unsafe {
            (gl.BindFramebuffer)(if es3 { GL_DRAW_FRAMEBUFFER } else { GL_FRAMEBUFFER }, self.fb);
            (gl.Disable)(GL_SCISSOR_TEST);
            if discard {
                (gl.Disable)(GL_RASTERIZER_DISCARD);
            }
            (gl.ClearColor)(0.0, 0.0, 0.0, 0.0);
            (gl.ColorMask)(1, 1, 1, 1);
            (gl.DepthMask)(1);
            (gl.ClearDepthf)(1.0);
            (gl.StencilMask)(0xFFFF_FFFF);
            (gl.ClearStencil)(0);
            (gl.Clear)(0x4000 | 0x0100 | 0x0400);
            (gl.ClearColor)(color[0], color[1], color[2], color[3]);
            (gl.ColorMask)(mask[0], mask[1], mask[2], mask[3]);
            (gl.DepthMask)(depth_mask as u8);
            (gl.ClearDepthf)(depth_value);
            (gl.StencilMaskSeparate)(0x0404, stencil_front as u32);
            (gl.StencilMaskSeparate)(0x0405, stencil_back as u32);
            (gl.ClearStencil)(stencil_clear);
            if scissor != 0 {
                (gl.Enable)(GL_SCISSOR_TEST);
            }
            if discard {
                (gl.Enable)(GL_RASTERIZER_DISCARD);
            }
            (gl.BindFramebuffer)(if es3 { GL_DRAW_FRAMEBUFFER } else { GL_FRAMEBUFFER }, draw_fb as u32);
        }
    }

    /// Resolves the multisampled drawing buffer into `resolve_fb`; leaves the bindings as they were.
    fn resolve(&self, gl: &Gl) {
        if self.resolve_fb == self.fb {
            return;
        }
        let es3 = self.version == 2;
        let read = get_int(gl, 0x8CAA);
        let draw = get_int(gl, 0x8CA6);
        let scissor = get_int(gl, GL_SCISSOR_TEST);
        let discard = es3 && get_int(gl, GL_RASTERIZER_DISCARD) != 0;
        // SAFETY: plain GL calls on the current context.
        unsafe {
            (gl.Disable)(GL_SCISSOR_TEST);
            if discard {
                (gl.Disable)(GL_RASTERIZER_DISCARD);
            }
            (gl.BindFramebuffer)(GL_READ_FRAMEBUFFER, self.fb);
            (gl.BindFramebuffer)(GL_DRAW_FRAMEBUFFER, self.resolve_fb);
            let (w, h) = (self.width.max(1), self.height.max(1));
            if es3 {
                (gl.BlitFramebuffer)(0, 0, w, h, 0, 0, w, h, 0x4000, GL_NEAREST);
            } else {
                (gl.BlitFramebufferANGLE)(0, 0, w, h, 0, 0, w, h, 0x4000, GL_NEAREST);
            }
            if scissor != 0 {
                (gl.Enable)(GL_SCISSOR_TEST);
            }
            if discard {
                (gl.Enable)(GL_RASTERIZER_DISCARD);
            }
            (gl.BindFramebuffer)(GL_READ_FRAMEBUFFER, read as u32);
            (gl.BindFramebuffer)(GL_DRAW_FRAMEBUFFER, draw as u32);
        }
    }

    /// The drawing buffer as top-down premultiplied RGBA8, as the compositor takes it.
    fn read_back(&self, gl: &Gl) -> Vec<u8> {
        self.resolve(gl);
        let es3 = self.version == 2;
        let (w, h) = (self.width.max(1) as usize, self.height.max(1) as usize);
        let mut rgba = vec![0u8; w * h * 4];
        let read = get_int(gl, 0x8CAA);
        let pack = [0x0D05, 0x0D02, 0x0D04, 0x0D03].map(|p| if es3 || p == 0x0D05 { get_int(gl, p) } else { 0 });
        let pbo = if es3 { get_int(gl, 0x88ED) } else { 0 };
        // SAFETY: `rgba` holds w * h RGBA8 pixels at pack alignment 4 and no row length or skips.
        unsafe {
            (gl.BindFramebuffer)(if es3 { GL_READ_FRAMEBUFFER } else { GL_FRAMEBUFFER }, self.resolve_fb);
            if es3 {
                (gl.BindBuffer)(0x88EB, 0);
                for p in [0x0D02, 0x0D04, 0x0D03] {
                    (gl.PixelStorei)(p, 0);
                }
            }
            (gl.PixelStorei)(0x0D05, 4);
            (gl.ReadPixels)(0, 0, w as i32, h as i32, GL_RGBA, GL_UNSIGNED_BYTE, rgba.as_mut_ptr() as MutPtr);
            (gl.PixelStorei)(0x0D05, pack[0]);
            if es3 {
                for (p, v) in [0x0D02, 0x0D04, 0x0D03].into_iter().zip(&pack[1..]) {
                    (gl.PixelStorei)(p, *v);
                }
                (gl.BindBuffer)(0x88EB, pbo as u32);
                (gl.BindFramebuffer)(GL_READ_FRAMEBUFFER, read as u32);
            } else {
                (gl.BindFramebuffer)(GL_FRAMEBUFFER, read as u32);
            }
        }
        let row = w * 4;
        let mut out = vec![0u8; rgba.len()];
        for y in 0..h {
            out[y * row..(y + 1) * row].copy_from_slice(&rgba[(h - 1 - y) * row..(h - y) * row]);
        }
        let alpha = has(self, FLAG_ALPHA);
        let premultiplied = has(self, FLAG_PREMULTIPLIED);
        for px in out.as_chunks_mut::<4>().0 {
            if !alpha {
                px[3] = 255;
            } else if !premultiplied {
                let a = px[3] as u32;
                for c in &mut px[..3] {
                    *c = ((*c as u32 * a + 127) / 255) as u8;
                }
            }
        }
        out
    }
}

fn canvases(state: &mut OpState) -> &mut GlCanvases {
    if !state.has::<GlCanvases>() {
        state.put(GlCanvases::default());
    }
    state.borrow_mut::<GlCanvases>()
}

/// The canvas `ctx`, made current in this thread's GL session.
fn current(state: &mut OpState, ctx: u32) -> Result<((), &'static Angle, &mut GlCanvas), JsErrorBox> {
    let a = angle()?;
    let c = canvases(state).list.get_mut(ctx as usize).ok_or_else(|| JsErrorBox::generic("unknown WebGL context"))?;
    bind(a, c.ctx);
    Ok(((), a, c))
}

/// Creates the context of canvas `node` (`version` 1 or 2) with the context attribute `flags`; returns its id.
#[op2(fast)]
fn op_ve_gl_create(state: &mut OpState, node: u32, w: i32, h: i32, version: u32, flags: u32) -> Result<u32, JsErrorBox> {
    let a = angle()?;
    const EGL_CONTEXT_MAJOR_VERSION: i32 = 0x3098;
    const EGL_CONTEXT_MINOR_VERSION: i32 = 0x30FB;
    const EGL_CONTEXT_WEBGL_COMPATIBILITY_ANGLE: i32 = 0x33AC;
    const EGL_ROBUST_RESOURCE_INITIALIZATION_ANGLE: i32 = 0x3453;
    const EGL_CONTEXT_BIND_GENERATES_RESOURCE_CHROMIUM: i32 = 0x33AD;
    const EGL_CONTEXT_CLIENT_ARRAYS_ENABLED_ANGLE: i32 = 0x3452;
    const EGL_CONTEXT_OPENGL_BACKWARDS_COMPATIBLE_ANGLE: i32 = 0x3483;
    let attrs = [
        EGL_CONTEXT_MAJOR_VERSION,
        if version == 2 { 3 } else { 2 },
        EGL_CONTEXT_MINOR_VERSION,
        0,
        EGL_CONTEXT_WEBGL_COMPATIBILITY_ANGLE,
        1,
        EGL_ROBUST_RESOURCE_INITIALIZATION_ANGLE,
        1,
        EGL_CONTEXT_BIND_GENERATES_RESOURCE_CHROMIUM,
        0,
        EGL_CONTEXT_CLIENT_ARRAYS_ENABLED_ANGLE,
        0,
        EGL_CONTEXT_OPENGL_BACKWARDS_COMPATIBLE_ANGLE,
        0,
        EGL_NONE,
    ];
    // SAFETY: the attribute list ends with EGL_NONE.
    let ctx = unsafe { (a.egl.CreateContext)(a.display, a.config, std::ptr::null(), attrs.as_ptr()) };
    if ctx.is_null() {
        // SAFETY: plain EGL call.
        return Err(JsErrorBox::generic(format!("eglCreateContext failed ({:#x})", unsafe { (a.egl.GetError)() })));
    }
    bind(a, ctx);
    let gl = &a.gl;
    if version == 1 {
        for ext in ["GL_ANGLE_framebuffer_multisample", "GL_ANGLE_framebuffer_blit", "GL_OES_packed_depth_stencil", "GL_OES_rgb8_rgba8"] {
            request(gl, ext);
        }
    }
    let mut c = GlCanvas {
        node: NodeId(node),
        ctx,
        version,
        flags,
        width: w,
        height: h,
        fb: new_name(gl.GenFramebuffers),
        resolve_fb: 0,
        texture: new_name(gl.GenTextures),
        color_rb: 0,
        depth_rb: new_name(gl.GenRenderbuffers),
    };
    if flags & FLAG_ANTIALIAS != 0 {
        c.resolve_fb = new_name(gl.GenFramebuffers);
        c.color_rb = new_name(gl.GenRenderbuffers);
    } else {
        c.resolve_fb = c.fb;
    }
    // SAFETY: plain GL calls; WebGL starts with the viewport and scissor box at the canvas size.
    unsafe {
        (gl.BindFramebuffer)(GL_FRAMEBUFFER, c.fb);
        (gl.Viewport)(0, 0, w, h);
        (gl.Scissor)(0, 0, w, h);
    }
    c.allocate(gl);
    let list = &mut canvases(state).list;
    list.push(c);
    Ok((list.len() - 1) as u32)
}

fn request(gl: &Gl, name: &str) {
    let Ok(name) = CString::new(name) else { return };
    // SAFETY: `name` is NUL-terminated.
    unsafe { (gl.RequestExtensionANGLE)(name.as_ptr()) };
    // SAFETY: plain GL call; an extension that cannot be enabled leaves INVALID_OPERATION, which the page must not see.
    unsafe { (gl.GetError)() };
}

/// The framebuffer that stands for the default one.
#[op2(fast)]
fn op_ve_gl_default_fb(state: &mut OpState, ctx: u32) -> Result<u32, JsErrorBox> {
    let (_lock, _, c) = current(state, ctx)?;
    Ok(c.fb)
}

/// Resolves the drawing buffer and returns the framebuffer that holds it single-sampled, for a read from the default
/// framebuffer (readPixels, copyTexImage2D).
#[op2(fast)]
fn op_ve_gl_resolve(state: &mut OpState, ctx: u32) -> Result<u32, JsErrorBox> {
    let (_lock, a, c) = current(state, ctx)?;
    c.resolve(&a.gl);
    Ok(c.resolve_fb)
}

#[op2(fast)]
fn op_ve_gl_resize(state: &mut OpState, ctx: u32, w: i32, h: i32) -> Result<(), JsErrorBox> {
    let (_lock, a, c) = current(state, ctx)?;
    if (c.width, c.height) != (w, h) {
        c.width = w;
        c.height = h;
        c.allocate(&a.gl);
    }
    Ok(())
}

#[op2]
#[serde]
fn op_ve_gl_names() -> (Vec<&'static str>, Vec<&'static str>) {
    (SCALAR_NAMES.to_vec(), DATA_NAMES.to_vec())
}

/// A GL call with numeric arguments only: `f` indexes `SCALAR_NAMES`.
#[op2(fast)]
#[allow(clippy::too_many_arguments)]
fn op_ve_gl(
    state: &mut OpState,
    ctx: u32,
    f: u32,
    a0: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    a4: f64,
    a5: f64,
    a6: f64,
    a7: f64,
    a8: f64,
    a9: f64,
) -> Result<f64, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    call_scalar(&a.gl, f, [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9]).ok_or_else(|| JsErrorBox::generic("unknown GL call"))
}

/// A GL call that reads or writes `data` (`f` indexes `DATA_NAMES`); with `null` the pointer is the byte `offset` into
/// the bound buffer object instead. js/webgl.js checks that `data` holds what the call touches.
#[op2(fast)]
#[allow(clippy::too_many_arguments)]
fn op_ve_gl_data(
    state: &mut OpState,
    ctx: u32,
    f: u32,
    a0: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    a4: f64,
    a5: f64,
    a6: f64,
    a7: f64,
    a8: f64,
    a9: f64,
    #[buffer] data: &mut [u8],
    null: bool,
    offset: f64,
) -> Result<f64, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let p = if null { offset as usize as *mut u8 } else { data.as_mut_ptr() };
    // SAFETY: js/webgl.js sized `data` for this call, or passes `null` with an offset into a bound GL buffer.
    unsafe { call_data(&a.gl, f, [a0, a1, a2, a3, a4, a5, a6, a7, a8, a9], p) }.ok_or_else(|| JsErrorBox::generic("unknown GL call"))
}

/// Creates (`id` 0) or deletes one object of `kind`: 0 buffer, 1 texture, 2 framebuffer, 3 renderbuffer, 4 vertex array,
/// 5 sampler, 6 vertex array of OES_vertex_array_object.
#[op2(fast)]
fn op_ve_gl_object(state: &mut OpState, ctx: u32, kind: u32, id: u32) -> Result<u32, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let (make, drop): (unsafe extern "system" fn(i32, *mut u32), unsafe extern "system" fn(i32, *const u32)) = match kind {
        0 => (gl.GenBuffers, gl.DeleteBuffers),
        1 => (gl.GenTextures, gl.DeleteTextures),
        2 => (gl.GenFramebuffers, gl.DeleteFramebuffers),
        3 => (gl.GenRenderbuffers, gl.DeleteRenderbuffers),
        4 => (gl.GenVertexArrays, gl.DeleteVertexArrays),
        5 => (gl.GenSamplers, gl.DeleteSamplers),
        6 => (gl.GenVertexArraysOES, gl.DeleteVertexArraysOES),
        _ => return Err(JsErrorBox::generic("unknown GL object kind")),
    };
    if id == 0 {
        return Ok(new_name(make));
    }
    // SAFETY: one name is read.
    unsafe { drop(1, &id) };
    Ok(0)
}

#[op2(fast)]
fn op_ve_gl_shader_source(state: &mut OpState, ctx: u32, shader: u32, #[string] source: &str) -> Result<(), JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let ptr = source.as_ptr() as *const c_char;
    let len = source.len() as i32;
    // SAFETY: one string with its length; GL copies it.
    unsafe { (a.gl.ShaderSource)(shader, 1, &ptr, &len) };
    Ok(())
}

/// The info log of a shader (`program` false) or a program.
#[op2]
#[string]
fn op_ve_gl_info_log(state: &mut OpState, ctx: u32, id: u32, program: bool) -> Result<String, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let mut len = 0;
    // SAFETY: INFO_LOG_LENGTH is one int; the log fits `buf`.
    unsafe {
        if program {
            (gl.GetProgramiv)(id, 0x8B84, &mut len)
        } else {
            (gl.GetShaderiv)(id, 0x8B84, &mut len)
        }
        let mut buf = vec![0u8; len.max(1) as usize];
        let mut written = 0;
        if program {
            (gl.GetProgramInfoLog)(id, buf.len() as i32, &mut written, buf.as_mut_ptr() as *mut c_char)
        } else {
            (gl.GetShaderInfoLog)(id, buf.len() as i32, &mut written, buf.as_mut_ptr() as *mut c_char)
        }
        buf.truncate(written.max(0) as usize);
        Ok(String::from_utf8_lossy(&buf).into_owned())
    }
}

/// A call that takes a name: 0 getAttribLocation, 1 getUniformLocation, 2 bindAttribLocation(`index`),
/// 3 getUniformBlockIndex, 4 getFragDataLocation.
#[op2(fast)]
fn op_ve_gl_named(state: &mut OpState, ctx: u32, f: u32, program: u32, index: u32, #[string] name: &str) -> Result<f64, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let Ok(name) = CString::new(name) else { return Ok(-1.0) };
    // SAFETY: `name` is NUL-terminated.
    unsafe {
        Ok(match f {
            0 => (gl.GetAttribLocation)(program, name.as_ptr()) as f64,
            1 => (gl.GetUniformLocation)(program, name.as_ptr()) as f64,
            2 => {
                (gl.BindAttribLocation)(program, index, name.as_ptr());
                0.0
            }
            3 => (gl.GetUniformBlockIndex)(program, name.as_ptr()) as f64,
            4 => (gl.GetFragDataLocation)(program, name.as_ptr()) as f64,
            _ => return Err(JsErrorBox::generic("unknown GL call")),
        })
    }
}

/// `[size, type, name]` of active attribute (`uniform` false) or uniform `index`, or null.
#[op2]
#[serde]
fn op_ve_gl_active(state: &mut OpState, ctx: u32, program: u32, index: u32, uniform: bool) -> Result<Option<(i32, u32, String)>, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let mut buf = vec![0u8; 1024];
    let (mut len, mut size, mut ty) = (0, 0, 0u32);
    // SAFETY: `buf` holds 1024 bytes.
    unsafe {
        let f = if uniform { gl.GetActiveUniform } else { gl.GetActiveAttrib };
        f(program, index, buf.len() as i32, &mut len, &mut size, &mut ty, buf.as_mut_ptr() as *mut c_char);
    }
    if ty == 0 {
        return Ok(None);
    }
    buf.truncate(len.max(0) as usize);
    Ok(Some((size, ty, String::from_utf8_lossy(&buf).into_owned())))
}

/// Numeric state: `kind` 0 integers (GetInteger64v), 1 floats, 2 booleans, 3 indexed integer at `index`. Returns 16
/// values; js/webgl.js keeps as many as the state has.
#[op2]
#[serde]
fn op_ve_gl_get(state: &mut OpState, ctx: u32, kind: u32, pname: u32, index: u32) -> Result<Vec<f64>, JsErrorBox> {
    let (_lock, a, c) = current(state, ctx)?;
    let gl = &a.gl;
    let es3 = c.version == 2;
    // SAFETY: every state is at most 16 values (the largest is COMPRESSED_TEXTURE_FORMATS, which js/webgl.js reads
    // only after NUM_COMPRESSED_TEXTURE_FORMATS says it fits).
    unsafe {
        Ok(match kind {
            0 if es3 => {
                let mut v = [0i64; 64];
                (gl.GetInteger64v)(pname, v.as_mut_ptr());
                v[..16].iter().map(|x| *x as f64).collect()
            }
            0 => {
                let mut v = [0i32; 64];
                (gl.GetIntegerv)(pname, v.as_mut_ptr());
                v[..16].iter().map(|x| *x as f64).collect()
            }
            1 => {
                let mut v = [0f32; 64];
                (gl.GetFloatv)(pname, v.as_mut_ptr());
                v[..16].iter().map(|x| *x as f64).collect()
            }
            2 => {
                let mut v = [0u8; 64];
                (gl.GetBooleanv)(pname, v.as_mut_ptr());
                v[..16].iter().map(|x| *x as f64).collect()
            }
            3 => {
                let mut v = [0i32; 64];
                (gl.GetIntegeri_v)(pname, index, v.as_mut_ptr());
                v[..16].iter().map(|x| *x as f64).collect()
            }
            _ => return Err(JsErrorBox::generic("unknown GL state kind")),
        })
    }
}

#[op2]
#[string]
fn op_ve_gl_string(state: &mut OpState, ctx: u32, pname: u32) -> Result<String, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    // SAFETY: GetString returns null or a NUL-terminated string owned by the context.
    let s = unsafe { (a.gl.GetString)(pname) };
    // SAFETY: as above.
    Ok(if s.is_null() { String::new() } else { unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned() })
}

/// Object parameters: `f` 0 GetShaderiv, 1 GetProgramiv, 2 GetBufferParameteriv, 3 GetRenderbufferParameteriv,
/// 4 GetTexParameteriv, 5 GetTexParameterfv, 6 GetFramebufferAttachmentParameteriv(a, b, c), 7 GetVertexAttribiv,
/// 8 GetVertexAttribfv, 9 GetActiveUniformBlockiv(a, b, c), 10 GetInternalformativ(a, b, c), 11
/// GetShaderPrecisionFormat (range, range, precision), 12 GetUniformfv, 13 GetUniformiv, 14 GetUniformuiv.
#[op2]
#[serde]
fn op_ve_gl_param(state: &mut OpState, ctx: u32, f: u32, a0: u32, a1: u32, a2: u32) -> Result<Vec<f64>, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let mut i = [0i32; 64];
    let mut fl = [0f32; 64];
    // SAFETY: every query writes at most 64 values (a uniform is at most a mat4, an active uniform block lists at most
    // MAX_UNIFORM_BLOCK... indices that js/webgl.js caps, internal formats list at most a handful of sample counts).
    unsafe {
        match f {
            0 => (gl.GetShaderiv)(a0, a1, i.as_mut_ptr()),
            1 => (gl.GetProgramiv)(a0, a1, i.as_mut_ptr()),
            2 => (gl.GetBufferParameteriv)(a0, a1, i.as_mut_ptr()),
            3 => (gl.GetRenderbufferParameteriv)(a0, a1, i.as_mut_ptr()),
            4 => (gl.GetTexParameteriv)(a0, a1, i.as_mut_ptr()),
            5 => {
                (gl.GetTexParameterfv)(a0, a1, fl.as_mut_ptr());
                return Ok(fl.iter().map(|x| *x as f64).collect());
            }
            6 => (gl.GetFramebufferAttachmentParameteriv)(a0, a1, a2, i.as_mut_ptr()),
            7 => (gl.GetVertexAttribiv)(a0, a1, i.as_mut_ptr()),
            8 => {
                (gl.GetVertexAttribfv)(a0, a1, fl.as_mut_ptr());
                return Ok(fl.iter().map(|x| *x as f64).collect());
            }
            9 => (gl.GetActiveUniformBlockiv)(a0, a1, a2, i.as_mut_ptr()),
            10 => (gl.GetInternalformativ)(a0, a1, a2, 64, i.as_mut_ptr()),
            11 => {
                (gl.GetShaderPrecisionFormat)(a0, a1, i.as_mut_ptr(), i.as_mut_ptr().add(2));
            }
            12 => {
                (gl.GetUniformfv)(a0, a1 as i32, fl.as_mut_ptr());
                return Ok(fl.iter().map(|x| *x as f64).collect());
            }
            13 => (gl.GetUniformiv)(a0, a1 as i32, i.as_mut_ptr()),
            14 => {
                let mut u = [0u32; 64];
                (gl.GetUniformuiv)(a0, a1 as i32, u.as_mut_ptr());
                return Ok(u.iter().map(|x| *x as f64).collect());
            }
            _ => return Err(JsErrorBox::generic("unknown GL query")),
        }
    }
    Ok(i.iter().map(|x| *x as f64).collect())
}

/// Enables the GL extension `name` for the page, as Chrome does for `getExtension`; false when ANGLE cannot.
#[op2(fast)]
fn op_ve_gl_extension(state: &mut OpState, ctx: u32, #[string] name: &str) -> Result<bool, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    let enabled = |gl: &Gl| -> bool {
        // SAFETY: GL_EXTENSIONS is a NUL-terminated string owned by the context.
        let s = unsafe { (gl.GetString)(0x1F03) };
        // SAFETY: as above.
        !s.is_null() && unsafe { CStr::from_ptr(s) }.to_string_lossy().split(' ').any(|e| e == name)
    };
    if enabled(gl) {
        return Ok(true);
    }
    request(gl, name);
    Ok(enabled(gl))
}

/// `getBufferSubData`: copies `out.len()` bytes at `offset` of the buffer bound to `target`.
#[op2(fast)]
fn op_ve_gl_buffer_read(state: &mut OpState, ctx: u32, target: u32, offset: f64, #[buffer] out: &mut [u8]) -> Result<bool, JsErrorBox> {
    let (_lock, a, _) = current(state, ctx)?;
    let gl = &a.gl;
    if out.is_empty() {
        return Ok(true);
    }
    // SAFETY: the mapping covers `out.len()` bytes when it succeeds.
    unsafe {
        let p = (gl.MapBufferRange)(target, offset as isize, out.len() as isize, 0x0001);
        if p.is_null() {
            return Ok(false);
        }
        std::ptr::copy_nonoverlapping(p as *const u8, out.as_mut_ptr(), out.len());
        (gl.UnmapBuffer)(target);
    }
    Ok(true)
}

/// Reads the canvas back into the page frames (Chrome's composite) and, without `preserveDrawingBuffer`, clears it. `seen` false: a frame
/// nobody looks at, so it is only cleared.
#[op2(fast)]
fn op_ve_gl_present(state: &mut OpState, ctx: u32, seen: bool) -> Result<(), JsErrorBox> {
    let (_lock, a, c) = current(state, ctx)?;
    let rgba = if seen { c.read_back(&a.gl) } else { Vec::new() };
    if !has(c, FLAG_PRESERVE) {
        c.clear(&a.gl);
    }
    if !seen {
        return Ok(());
    }
    let frame =
        CanvasFrame { width: c.width.max(1) as u32, height: c.height.max(1) as u32, version: FRAMES.fetch_add(1, Ordering::Relaxed), rgba: rgba.into() };
    let node = c.node;
    state.borrow_mut::<PageState>().canvas_frames.insert(node, frame);
    Ok(())
}

/// Puts the drawing buffer of context `ctx` in the page's image cache under the returned url, for a 2d `drawImage`.
#[op2]
#[string]
fn op_ve_gl_snapshot(state: &mut OpState, ctx: u32) -> Result<String, JsErrorBox> {
    let (_lock, a, c) = current(state, ctx)?;
    let rgba = c.read_back(&a.gl);
    let mut bitmap =
        ve_canvas::Bitmap::new(c.width.max(1) as u32, c.height.max(1) as u32).ok_or_else(|| JsErrorBox::generic("the drawing buffer is too large"))?;
    bitmap.data_mut().copy_from_slice(&rgba);
    let url = format!("ve-gl:{ctx}");
    state.borrow_mut::<PageState>().images.insert(url.clone(), Some(Arc::new(bitmap)));
    Ok(url)
}

/// Stages the straight RGBA pixels of a DOM source for `op_ve_gl_tex_staged`: `kind` 0 a 2d canvas (`id`, `w` x `h`),
/// 1 an image `url`, 2 a WebGL canvas (context `id`), 3 ImageData `bytes` of `w` x `h`. Returns `[width, height]`, or
/// `[]` when the source has no pixels.
#[op2]
#[serde]
fn op_ve_gl_source(state: &mut OpState, kind: u32, id: u32, w: u32, h: u32, #[string] url: String, #[buffer] bytes: &[u8]) -> Result<Vec<u32>, JsErrorBox> {
    let staged = match kind {
        0 => {
            let s = state.borrow_mut::<PageState>();
            Some(match s.canvas_pixels(id) {
                Some(p) => (p.width(), p.height(), unpremultiplied(p.data())),
                None => (w, h, vec![0; (w * h * 4) as usize]),
            })
        }
        1 => crate::ops::load_bitmap(state.borrow_mut::<PageState>(), &url).map(|b| (b.width(), b.height(), unpremultiplied(b.data()))),
        2 => {
            let (_lock, a, c) = current(state, id)?;
            let mut rgba = c.read_back(&a.gl);
            if has(c, FLAG_ALPHA) {
                rgba = unpremultiplied(&rgba);
            }
            Some((c.width.max(1) as u32, c.height.max(1) as u32, rgba))
        }
        3 if bytes.len() == (w * h * 4) as usize => Some((w, h, bytes.to_vec())),
        _ => None,
    };
    let dims = staged.as_ref().map_or_else(Vec::new, |(w, h, _)| vec![*w, *h]);
    canvases(state).staged = staged;
    Ok(dims)
}

fn unpremultiplied(premul: &[u8]) -> Vec<u8> {
    let mut out = premul.to_vec();
    for px in out.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    out
}

/// Uploads the staged source: `f` 0 texImage2D, 1 texSubImage2D, 2 texImage3D, 3 texSubImage3D, with the arguments of
/// that call minus width, height, depth and the pixels (`a` = target, level, internalformat or x, y, z, format, type).
/// The pixels are flipped (`flip`), premultiplied (`premultiply`) and packed into `format`/`type` first, as Blink does.
#[op2(fast)]
#[allow(clippy::too_many_arguments)]
fn op_ve_gl_tex_staged(
    state: &mut OpState,
    ctx: u32,
    f: u32,
    target: u32,
    level: i32,
    a2: i32,
    a3: i32,
    a4: i32,
    format: u32,
    ty: u32,
    flip: bool,
    premultiply: bool,
) -> Result<(), JsErrorBox> {
    let Some((w, h, mut rgba)) = canvases(state).staged.take() else { return Err(JsErrorBox::generic("no staged texture source")) };
    if flip {
        let row = w as usize * 4;
        let rows: Vec<&[u8]> = rgba.chunks_exact(row).rev().collect();
        rgba = rows.concat();
    }
    if premultiply {
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = px[3] as u32;
            for c in &mut px[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    let packed = pack(&rgba, format, ty).ok_or_else(|| {
        JsErrorBox::type_error(format!("WebGL: texImage from a DOM source to format {format:#x} type {ty:#x} is not supported by the engine"))
    })?;
    let (_lock, a, c) = current(state, ctx)?;
    let gl = &a.gl;
    let es3 = c.version == 2;
    let unpack = [0x0CF5, 0x0CF2, 0x0CF4, 0x0CF3, 0x806E, 0x806D].map(|p| if es3 || p == 0x0CF5 { get_int(gl, p) } else { 0 });
    let pbo = if es3 { get_int(gl, 0x88EF) } else { 0 };
    let (w, h) = (w as i32, h as i32);
    let p = packed.as_ptr() as Ptr;
    // SAFETY: `packed` holds w * h pixels of `format`/`type`, tightly packed at unpack alignment 1.
    unsafe {
        (gl.PixelStorei)(0x0CF5, 1);
        if es3 {
            (gl.BindBuffer)(0x88EC, 0);
            for p in [0x0CF2, 0x0CF4, 0x0CF3, 0x806E, 0x806D] {
                (gl.PixelStorei)(p, 0);
            }
        }
        match f {
            0 => (gl.TexImage2D)(target, level, a2, w, h, 0, format, ty, p),
            1 => (gl.TexSubImage2D)(target, level, a2, a3, w, h, format, ty, p),
            2 => (gl.TexImage3D)(target, level, a2, w, h, 1, 0, format, ty, p),
            3 => (gl.TexSubImage3D)(target, level, a2, a3, a4, w, h, 1, format, ty, p),
            _ => {}
        }
        (gl.PixelStorei)(0x0CF5, unpack[0]);
        if es3 {
            for (p, v) in [0x0CF2, 0x0CF4, 0x0CF3, 0x806E, 0x806D].into_iter().zip(&unpack[1..]) {
                (gl.PixelStorei)(p, *v);
            }
            (gl.BindBuffer)(0x88EC, pbo as u32);
        }
    }
    Ok(())
}

/// Straight RGBA8 packed into the client format of an upload, or None when the engine does not convert to it.
fn pack(rgba: &[u8], format: u32, ty: u32) -> Option<Vec<u8>> {
    const RED: u32 = 0x1903;
    const RG: u32 = 0x8227;
    const ALPHA: u32 = 0x1906;
    const LUMINANCE: u32 = 0x1909;
    const LUMINANCE_ALPHA: u32 = 0x190A;
    const SRGB_ALPHA_EXT: u32 = 0x8C42;
    const SRGB_EXT: u32 = 0x8C40;
    if ty != GL_UNSIGNED_BYTE {
        return None;
    }
    let pick: &[usize] = match format {
        GL_RGBA | SRGB_ALPHA_EXT => return Some(rgba.to_vec()),
        GL_RGB | SRGB_EXT => &[0, 1, 2],
        RED | LUMINANCE => &[0],
        RG => &[0, 1],
        ALPHA => &[3],
        LUMINANCE_ALPHA => &[0, 3],
        _ => return None,
    };
    Some(rgba.as_chunks::<4>().0.iter().flat_map(|px| pick.iter().map(move |&i| px[i])).collect())
}

deno_core::extension!(
    ve_webgl,
    ops = [
        op_ve_gl_create,
        op_ve_gl_default_fb,
        op_ve_gl_resolve,
        op_ve_gl_resize,
        op_ve_gl_names,
        op_ve_gl,
        op_ve_gl_data,
        op_ve_gl_object,
        op_ve_gl_shader_source,
        op_ve_gl_info_log,
        op_ve_gl_named,
        op_ve_gl_active,
        op_ve_gl_get,
        op_ve_gl_string,
        op_ve_gl_param,
        op_ve_gl_extension,
        op_ve_gl_buffer_read,
        op_ve_gl_present,
        op_ve_gl_snapshot,
        op_ve_gl_source,
        op_ve_gl_tex_staged,
    ]
);

#[cfg(test)]
mod tests {
    use super::{ANGLE_REVISION, names_revision};

    #[test]
    fn a_label_names_the_revision_next_to_any_punctuation() {
        assert!(names_revision(&format!("angle {ANGLE_REVISION} (Metal only)\n")));
        assert!(names_revision(&format!("angle {ANGLE_REVISION}, Metal only")));
        assert!(!names_revision(&format!("angle {ANGLE_REVISION}0")));
        assert!(!names_revision("angle 127e783"));
        assert!(!names_revision(""));
    }
}
