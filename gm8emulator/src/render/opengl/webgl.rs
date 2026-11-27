//! WebGL 2 "platform" for the browser build: the page's canvas is the window.
//! The context itself is made in JS (gm8web library, gm8_gl_init); GL functions come from
//! emscripten's WebGL bindings through emscripten_webgl_get_proc_address.

use ramen::{connection::Connection, window::Window};
use std::os::raw::{c_char, c_void};

unsafe extern "C" {
    fn gm8_gl_init() -> i32;
    fn emscripten_webgl_get_proc_address(name: *const c_char) -> *const c_void;
}

static mut LOAD_BUF: Vec<u8> = Vec::new();

pub struct PlatformImpl {
    _context: i32,
}

impl PlatformImpl {
    pub unsafe fn new(_connection: &Connection, _window: &Window) -> Result<Self, String> {
        let context = gm8_gl_init();
        if context <= 0 {
            return Err("couldn't create a WebGL 2 context".into())
        }
        Ok(PlatformImpl { _context: context })
    }

    #[allow(static_mut_refs)]
    pub unsafe fn get_function_loader() -> Result<Box<dyn FnMut(&'static str) -> *const c_void>, String> {
        Ok(Box::new(|name: &'static str| unsafe {
            LOAD_BUF.clear();
            LOAD_BUF.extend_from_slice(name.as_bytes());
            LOAD_BUF.push(0);
            emscripten_webgl_get_proc_address(LOAD_BUF.as_ptr().cast())
        }) as _)
    }

    #[allow(static_mut_refs)]
    pub unsafe fn clean_function_loader() {
        LOAD_BUF = Vec::new();
    }

    // The browser shows the canvas when control goes back to it (the frame limiter's sleep).
    pub unsafe fn swap_buffers(&self) {}

    pub unsafe fn set_swap_interval(&self, _n: u32) -> bool {
        false
    }

    pub unsafe fn get_swap_interval(&self) -> u32 {
        0
    }

    pub unsafe fn wait_vsync(&self) {}
}

/// The GL 3.3 bindings with the calls WebGL 2 lacks (or does differently) emulated:
/// BGRA uploads, float depth textures, glGetTexLevelParameteriv, glGetTexImage, glProvokingVertex.
/// Everything else goes straight through (Deref).
pub mod compat {
    use super::super::gl::{
        self,
        types::{GLenum, GLint, GLsizei, GLuint},
    };
    use std::{cell::{Cell, RefCell}, collections::HashMap, os::raw::c_void};

    pub struct Gl {
        inner: gl::Gl,
        bound_texture: Cell<GLuint>,
        // texture id -> (width, height) of level 0
        sizes: RefCell<HashMap<GLuint, (GLint, GLint)>>,
        scratch_fbo: Cell<GLuint>,
    }

    impl std::ops::Deref for Gl {
        type Target = gl::Gl;

        fn deref(&self) -> &gl::Gl {
            &self.inner
        }
    }

    fn bgra_to_rgba(pixels: *const c_void, width: GLsizei, height: GLsizei) -> Vec<u8> {
        let len = (width.max(0) as usize) * (height.max(0) as usize) * 4;
        let mut out = unsafe { std::slice::from_raw_parts(pixels as *const u8, len) }.to_vec();
        for px in out.chunks_exact_mut(4) {
            px.swap(0, 2);
        }
        out
    }

    fn depth_f32_to_u32(pixels: *const c_void, width: GLsizei, height: GLsizei) -> Vec<u32> {
        let len = (width.max(0) as usize) * (height.max(0) as usize);
        let src = unsafe { std::slice::from_raw_parts(pixels as *const f32, len) };
        src.iter().map(|&d| (d.clamp(0.0, 1.0) as f64 * u32::MAX as f64) as u32).collect()
    }

    #[allow(non_snake_case)]
    impl Gl {
        pub fn load_with<F>(loadfn: F) -> Self
        where
            F: FnMut(&'static str) -> *const c_void,
        {
            Self {
                inner: gl::Gl::load_with(loadfn),
                bound_texture: Cell::new(0),
                sizes: RefCell::new(HashMap::new()),
                scratch_fbo: Cell::new(0),
            }
        }

        pub unsafe fn BindTexture(&self, target: GLenum, texture: GLuint) {
            if target == gl::TEXTURE_2D {
                self.bound_texture.set(texture);
            }
            unsafe { self.inner.BindTexture(target, texture) }
        }

        pub unsafe fn DeleteTextures(&self, n: GLsizei, textures: *const GLuint) {
            unsafe {
                if n > 0 && !textures.is_null() {
                    let ids = std::slice::from_raw_parts(textures, n as usize);
                    let mut sizes = self.sizes.borrow_mut();
                    for id in ids {
                        sizes.remove(id);
                        if self.bound_texture.get() == *id {
                            self.bound_texture.set(0);
                        }
                    }
                }
                self.inner.DeleteTextures(n, textures)
            }
        }

        pub unsafe fn TexImage2D(
            &self,
            target: GLenum,
            level: GLint,
            internalformat: GLint,
            width: GLsizei,
            height: GLsizei,
            border: GLint,
            format: GLenum,
            type_: GLenum,
            pixels: *const c_void,
        ) {
            if target == gl::TEXTURE_2D && level == 0 {
                self.sizes.borrow_mut().insert(self.bound_texture.get(), (width, height));
            }
            let g = &self.inner;
            unsafe {
                if format == gl::BGRA {
                    if pixels.is_null() {
                        g.TexImage2D(target, level, internalformat, width, height, border, gl::RGBA, type_, pixels)
                    } else {
                        let data = bgra_to_rgba(pixels, width, height);
                        g.TexImage2D(target, level, internalformat, width, height, border, gl::RGBA, type_, data.as_ptr().cast())
                    }
                } else if format == gl::DEPTH_COMPONENT && type_ == gl::FLOAT {
                    // WebGL 2 wants sized depth formats with integer types
                    let internalformat = match internalformat as GLenum {
                        gl::DEPTH_COMPONENT16 | gl::DEPTH_COMPONENT24 => internalformat,
                        _ => gl::DEPTH_COMPONENT24 as GLint,
                    };
                    if pixels.is_null() {
                        g.TexImage2D(target, level, internalformat, width, height, border, format, gl::UNSIGNED_INT, pixels)
                    } else {
                        let data = depth_f32_to_u32(pixels, width, height);
                        g.TexImage2D(target, level, internalformat, width, height, border, format, gl::UNSIGNED_INT, data.as_ptr().cast())
                    }
                } else {
                    g.TexImage2D(target, level, internalformat, width, height, border, format, type_, pixels)
                }
            }
        }

        pub unsafe fn TexSubImage2D(
            &self,
            target: GLenum,
            level: GLint,
            xoffset: GLint,
            yoffset: GLint,
            width: GLsizei,
            height: GLsizei,
            format: GLenum,
            type_: GLenum,
            pixels: *const c_void,
        ) {
            unsafe {
                if format == gl::BGRA && !pixels.is_null() {
                    let data = bgra_to_rgba(pixels, width, height);
                    self.inner.TexSubImage2D(target, level, xoffset, yoffset, width, height, gl::RGBA, type_, data.as_ptr().cast())
                } else {
                    self.inner.TexSubImage2D(target, level, xoffset, yoffset, width, height, format, type_, pixels)
                }
            }
        }

        pub unsafe fn CopyTexImage2D(
            &self,
            target: GLenum,
            level: GLint,
            internalformat: GLenum,
            x: GLint,
            y: GLint,
            width: GLsizei,
            height: GLsizei,
            border: GLint,
        ) {
            if target == gl::TEXTURE_2D && level == 0 {
                self.sizes.borrow_mut().insert(self.bound_texture.get(), (width, height));
            }
            unsafe { self.inner.CopyTexImage2D(target, level, internalformat, x, y, width, height, border) }
        }

        pub unsafe fn GetTexLevelParameteriv(&self, _target: GLenum, _level: GLint, pname: GLenum, params: *mut GLint) {
            let (w, h) = self.sizes.borrow().get(&self.bound_texture.get()).copied().unwrap_or((0, 0));
            unsafe {
                *params = match pname {
                    gl::TEXTURE_WIDTH => w,
                    gl::TEXTURE_HEIGHT => h,
                    _ => 0,
                };
            }
        }

        /// Reads the bound texture back through a scratch framebuffer. Depth can't be read in WebGL: all 1.0.
        pub unsafe fn GetTexImage(&self, _target: GLenum, _level: GLint, format: GLenum, type_: GLenum, pixels: *mut c_void) {
            let tex = self.bound_texture.get();
            let (w, h) = self.sizes.borrow().get(&tex).copied().unwrap_or((0, 0));
            if w <= 0 || h <= 0 {
                return
            }
            unsafe {
                if format == gl::DEPTH_COMPONENT {
                    std::slice::from_raw_parts_mut(pixels as *mut f32, (w * h) as usize).fill(1.0);
                    return
                }
                let g = &self.inner;
                if self.scratch_fbo.get() == 0 {
                    let mut fbo = 0;
                    g.GenFramebuffers(1, &mut fbo);
                    self.scratch_fbo.set(fbo);
                }
                let mut old_read = 0;
                g.GetIntegerv(gl::READ_FRAMEBUFFER_BINDING, &mut old_read);
                g.BindFramebuffer(gl::READ_FRAMEBUFFER, self.scratch_fbo.get());
                g.FramebufferTexture2D(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, tex, 0);
                let (fmt, swap) = if format == gl::BGRA { (gl::RGBA, true) } else { (format, false) };
                g.ReadPixels(0, 0, w, h, fmt, type_, pixels);
                if swap {
                    for px in std::slice::from_raw_parts_mut(pixels as *mut u8, (w * h * 4) as usize).chunks_exact_mut(4) {
                        px.swap(0, 2);
                    }
                }
                g.FramebufferTexture2D(gl::READ_FRAMEBUFFER, gl::COLOR_ATTACHMENT0, gl::TEXTURE_2D, 0, 0);
                g.BindFramebuffer(gl::READ_FRAMEBUFFER, old_read as GLuint);
            }
        }

        // set in JS (WEBGL_provoking_vertex) when the context is made
        pub unsafe fn ProvokingVertex(&self, _mode: GLenum) {}
    }
}
