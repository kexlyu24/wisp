//! Shared `wgpu` DX12/WARP device context and GPU rendering passes.
#![allow(dead_code)]

pub mod backdrop;
pub mod egui_pass;
pub mod silhouette;
pub mod surface;

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

/// Shared `wgpu` instance, adapter, device, and queue serving both the notch and Settings windows.
pub(crate) struct GpuContext {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub is_warp: bool,
}

impl GpuContext {
    /// Initializes a DX12 hardware adapter first, falling back to Microsoft WARP (software CPU
    /// adapter) on headless CI runners or systems without a DX12 GPU.
    pub fn new() -> Result<Self, String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::DX12,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });

        let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: None,
            force_fallback_adapter: false,
            ..Default::default()
        }))
        .or_else(|_| {
            block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::None,
                compatible_surface: None,
                force_fallback_adapter: true,
                ..Default::default()
            }))
        })
        .map_err(|e| format!("wgpu request_adapter failed: {e}"))?;

        let info = adapter.get_info();
        let is_warp = info.device_type == wgpu::DeviceType::Cpu;

        let (device, queue) = block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("wisp_gpu_device"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::downlevel_defaults().using_resolution(adapter.limits()),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        }))
        .map_err(|e| format!("wgpu request_device failed: {e}"))?;

        Ok(Self {
            instance,
            adapter,
            device,
            queue,
            is_warp,
        })
    }
}

/// Minimal single-threaded future poller for synchronous `wgpu` initialization calls (avoids
/// pulling in an async runtime crate).
pub(crate) fn block_on<F: Future>(future: F) -> F::Output {
    unsafe fn clone(_: *const ()) -> RawWaker {
        noop_raw_waker()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}

    const VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    fn noop_raw_waker() -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }

    let waker = unsafe { Waker::from_raw(noop_raw_waker()) };
    let mut cx = Context::from_waker(&waker);
    let mut fut = Box::pin(future);
    loop {
        match Pin::as_mut(&mut fut).poll(&mut cx) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
