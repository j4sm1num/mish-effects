// SPDX-License-Identifier: GPL-3.0-only
//! Hardware decoding through FFmpeg's hwaccel API.
//!
//! The decoder gets a device context; FFmpeg then offers the hardware pixel format in the
//! `get_format` callback when the device can decode the stream, and falls back to software
//! by itself when it cannot. Decoded hardware frames are copied to system memory, which is
//! the shared memory path of ADR 001; handing the surface to the GPU without a copy is a
//! later step (ADR 009).

use ff::ffi;
use ffmpeg_next as ff;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};

/// No decoder gets a device any more.
static WITHOUT: AtomicBool = AtomicBool::new(false);

/// From now on the processor decodes everything.
pub fn do_without() {
    WITHOUT.store(true, Ordering::Relaxed);
}

/// Device types to try, best first, on this system.
pub fn candidates() -> &'static [(ffi::AVHWDeviceType, &'static str)] {
    use ffi::AVHWDeviceType::*;
    #[cfg(target_os = "macos")]
    return &[(AV_HWDEVICE_TYPE_VIDEOTOOLBOX, "videotoolbox")];
    #[cfg(target_os = "windows")]
    return &[
        (AV_HWDEVICE_TYPE_D3D11VA, "d3d11va"),
        (AV_HWDEVICE_TYPE_CUDA, "cuda"),
    ];
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return &[
        (AV_HWDEVICE_TYPE_VAAPI, "vaapi"),
        (AV_HWDEVICE_TYPE_CUDA, "cuda"),
    ];
}

/// The pixel format a codec uses for frames of `device`, if the codec supports it.
fn hw_format(
    codec: *const ffi::AVCodec,
    device: ffi::AVHWDeviceType,
) -> Option<ffi::AVPixelFormat> {
    for i in 0.. {
        // SAFETY: `codec` is a valid codec from FFmpeg's registry; the function returns
        // null past the last configuration.
        #[allow(unsafe_code)]
        let cfg = unsafe { ffi::avcodec_get_hw_config(codec, i) };
        if cfg.is_null() {
            return None;
        }
        // SAFETY: non-null configurations point into the codec's static table.
        #[allow(unsafe_code)]
        let cfg = unsafe { &*cfg };
        if cfg.methods & ffi::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
            && cfg.device_type == device
        {
            return Some(cfg.pix_fmt);
        }
    }
    None
}

/// Picks the hardware format stored in `opaque` when offered, else the first software
/// format, so a stream the device cannot decode silently goes to software.
#[allow(unsafe_code)]
unsafe extern "C" fn get_format(
    ctx: *mut ffi::AVCodecContext,
    fmts: *const ffi::AVPixelFormat,
) -> ffi::AVPixelFormat {
    // SAFETY: FFmpeg passes its own codec context and a list ending in AV_PIX_FMT_NONE.
    unsafe {
        let want = (*ctx).opaque as isize as i32;
        let mut first_sw = ffi::AVPixelFormat::AV_PIX_FMT_NONE;
        let mut p = fmts;
        while *p != ffi::AVPixelFormat::AV_PIX_FMT_NONE {
            if *p as i32 == want {
                return *p;
            }
            let d = ffi::av_pix_fmt_desc_get(*p);
            if first_sw == ffi::AVPixelFormat::AV_PIX_FMT_NONE
                && !d.is_null()
                && (*d).flags & ffi::AV_PIX_FMT_FLAG_HWACCEL as u64 == 0
            {
                first_sw = *p;
            }
            p = p.add(1);
        }
        first_sw
    }
}

/// Attaches a hardware device to a decoder context that is not open yet. Returns the
/// device name and its pixel format when a device was created.
pub fn attach(ctx: &mut ff::codec::Context) -> Option<(&'static str, ffi::AVPixelFormat)> {
    if WITHOUT.load(Ordering::Relaxed) {
        return None;
    }
    // SAFETY: the context is valid and not opened yet; we only read its codec id.
    #[allow(unsafe_code)]
    let id = unsafe { (*ctx.as_mut_ptr()).codec_id };
    // SAFETY: plain lookup in FFmpeg's codec registry.
    #[allow(unsafe_code)]
    let codec = unsafe { ffi::avcodec_find_decoder(id) };
    if codec.is_null() {
        return None;
    }
    // Test hook: only this kind of device, so that a second choice can be tried on a
    // machine where the first one works.
    #[cfg(debug_assertions)]
    let only = std::env::var("MISH_MEDIA_HELPER_HW_ONLY").ok();
    for &(kind, name) in candidates() {
        #[cfg(debug_assertions)]
        if only.as_deref().is_some_and(|o| o != name) {
            continue;
        }
        let Some(fmt) = hw_format(codec, kind) else {
            continue;
        };
        let mut dev: *mut ffi::AVBufferRef = ptr::null_mut();
        // SAFETY: `dev` receives a new reference on success; no device name or options.
        #[allow(unsafe_code)]
        let r =
            unsafe { ffi::av_hwdevice_ctx_create(&mut dev, kind, ptr::null(), ptr::null_mut(), 0) };
        if r < 0 || dev.is_null() {
            continue;
        }
        // SAFETY: the context is not open; it takes its own reference to the device, and
        // we drop ours. `opaque` carries the wanted format to `get_format`.
        #[allow(unsafe_code)]
        unsafe {
            let c = ctx.as_mut_ptr();
            (*c).hw_device_ctx = ffi::av_buffer_ref(dev);
            (*c).opaque = fmt as i32 as isize as *mut std::ffi::c_void;
            (*c).get_format = Some(get_format);
            ffi::av_buffer_unref(&mut dev);
        }
        return Some((name, fmt));
    }
    None
}

/// True if a decoded frame lives in device memory.
pub fn is_hw_frame(frame: &ff::frame::Video) -> bool {
    // SAFETY: reading a field of a valid frame.
    #[allow(unsafe_code)]
    unsafe {
        !(*frame.as_ptr()).hw_frames_ctx.is_null()
    }
}

/// Copies a hardware frame to system memory, keeping timestamps and color tags.
pub fn download(frame: &ff::frame::Video) -> Result<ff::frame::Video, String> {
    let mut sw = ff::frame::Video::empty();
    // SAFETY: both frames are valid; `sw` is empty, so FFmpeg allocates its buffers in
    // the device's preferred software format.
    #[allow(unsafe_code)]
    unsafe {
        let r = ffi::av_hwframe_transfer_data(sw.as_mut_ptr(), frame.as_ptr(), 0);
        if r < 0 {
            return Err(format!("hardware frame download failed ({r})"));
        }
        ffi::av_frame_copy_props(sw.as_mut_ptr(), frame.as_ptr());
    }
    Ok(sw)
}
