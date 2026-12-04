// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The real [`Backend`]: machines on the system virtualization framework.
//!
//! Each machine gets its own serial queue, and every call on it (and every
//! completion handler) runs there, as the framework requires. A plan maps
//! onto: the Linux boot loader, the generic platform, one virtio block
//! device per disk, one virtio-fs device per linked folder, one virtio
//! socket device (the wire), an entropy device and a console written to a
//! log file. There is no network device.
//!
//! Saving and restoring machine state needs Apple silicon and macOS 14;
//! [`VzBackend::capabilities`] reports it and the driver checks it.
//!
//! The process needs the virtualization entitlement. Not exercised by the
//! hermetic tests; real boots run on the Mac runners.

use std::collections::BTreeMap;
use std::os::fd::{BorrowedFd, OwnedFd};
use std::path::Path;
use std::sync::Mutex;

use async_trait::async_trait;
use block2::RcBlock;
use cell::{Capabilities, CellError, CellId, Wire};
use dispatch2::{DispatchQueue, DispatchRetained};
use objc2::AllocAnyThread;
use objc2::rc::Retained;
use objc2_foundation::{
    NSArray, NSError, NSOperatingSystemVersion, NSProcessInfo, NSString, NSURL,
};
use objc2_virtualization::{
    VZBootLoader, VZDirectoryShare, VZDiskImageStorageDeviceAttachment, VZFileSerialPortAttachment,
    VZGenericPlatformConfiguration, VZLinuxBootLoader, VZSerialPortAttachment, VZSharedDirectory,
    VZSingleDirectoryShare, VZVirtioBlockDeviceConfiguration,
    VZVirtioConsoleDeviceSerialPortConfiguration, VZVirtioEntropyDeviceConfiguration,
    VZVirtioFileSystemDeviceConfiguration, VZVirtioSocketConnection, VZVirtioSocketDevice,
    VZVirtioSocketDeviceConfiguration, VZVirtualMachine, VZVirtualMachineConfiguration,
    VZVirtualMachineState,
};
use tokio::sync::oneshot;

use crate::driver::Backend;
use crate::plan::MachinePlan;

/// A machine handle that crosses threads only to be used on its queue.
#[derive(Clone)]
struct Vm(Retained<VZVirtualMachine>);

// SAFETY: retain and release are thread-safe; every method call on the
// machine happens inside a closure run on the machine's own serial queue
// (see `Machine::run`), which is the framework's threading rule.
unsafe impl Send for Vm {}
// SAFETY: as above; shared references are only dereferenced on the queue.
unsafe impl Sync for Vm {}

struct Machine {
    vm: Vm,
    queue: DispatchRetained<DispatchQueue>,
}

impl Machine {
    /// Run `op` on the machine's queue and wait for its completion handler.
    async fn run<T: Send + 'static>(
        &self,
        op: impl FnOnce(&VZVirtualMachine, Reply<T>) + Send + 'static,
    ) -> Result<T, CellError> {
        let (tx, rx) = oneshot::channel();
        let vm = self.vm.clone();
        self.queue.exec_async(move || {
            // Capture the whole wrapper, not its non-`Send` field.
            let vm = vm;
            op(&vm.0, Reply(Mutex::new(Some(tx))))
        });
        rx.await
            .map_err(|_| CellError::Driver("the machine dropped its reply".into()))?
            .map_err(CellError::Driver)
    }
}

/// The one-shot answer of a completion handler, callable from a `Fn` block.
struct Reply<T>(Mutex<Option<oneshot::Sender<Result<T, String>>>>);

impl<T> Reply<T> {
    fn send(&self, result: Result<T, String>) {
        if let Some(tx) = self.0.lock().unwrap().take() {
            let _ = tx.send(result);
        }
    }
}

impl Reply<()> {
    /// A completion handler that reports an optional error.
    fn block(self) -> RcBlock<dyn Fn(*mut NSError)> {
        RcBlock::new(move |err: *mut NSError| {
            // SAFETY: the framework passes nil or an error valid for the
            // duration of the call.
            self.send(match unsafe { err.as_ref() } {
                None => Ok(()),
                Some(e) => Err(describe(e)),
            })
        })
    }
}

fn describe(e: &NSError) -> String {
    e.localizedDescription().to_string()
}

fn url(path: &Path) -> Retained<NSURL> {
    NSURL::fileURLWithPath(&NSString::from_str(&path.to_string_lossy()))
}

/// The framework configuration for a plan.
///
/// # Safety
///
/// Calls the framework's configuration setters; the objects are fresh and
/// owned by this function until returned.
unsafe fn configure(plan: &MachinePlan) -> Result<Retained<VZVirtualMachineConfiguration>, String> {
    let err = |e: Retained<NSError>| describe(&e);
    // SAFETY (whole body): every object below is freshly allocated, used on
    // this thread only, and passed arguments of the types the framework
    // documents for each setter.
    unsafe {
        let config = VZVirtualMachineConfiguration::new();
        config.setCPUCount(usize::from(plan.vcpus));
        config.setMemorySize(plan.memory_bytes);
        config.setPlatform(&VZGenericPlatformConfiguration::new());

        let boot =
            VZLinuxBootLoader::initWithKernelURL(VZLinuxBootLoader::alloc(), &url(&plan.kernel));
        boot.setCommandLine(&NSString::from_str(&plan.cmdline));
        if let Some(initrd) = &plan.initrd {
            boot.setInitialRamdiskURL(Some(&url(initrd)));
        }
        let boot: &VZBootLoader = &boot;
        config.setBootLoader(Some(boot));

        let mut disks = Vec::new();
        for d in &plan.disks {
            let attachment = VZDiskImageStorageDeviceAttachment::initWithURL_readOnly_error(
                VZDiskImageStorageDeviceAttachment::alloc(),
                &url(&d.path),
                d.read_only,
            )
            .map_err(err)?;
            let device = VZVirtioBlockDeviceConfiguration::initWithAttachment(
                VZVirtioBlockDeviceConfiguration::alloc(),
                &attachment,
            );
            device.setBlockDeviceIdentifier(&NSString::from_str(&d.id));
            disks.push(device.into_super());
        }
        config.setStorageDevices(&NSArray::from_retained_slice(&disks));

        let mut shares = Vec::new();
        for s in &plan.shares {
            let dir = VZSharedDirectory::initWithURL_readOnly(
                VZSharedDirectory::alloc(),
                &url(&s.host_path),
                s.read_only,
            );
            let share =
                VZSingleDirectoryShare::initWithDirectory(VZSingleDirectoryShare::alloc(), &dir);
            let device = VZVirtioFileSystemDeviceConfiguration::initWithTag(
                VZVirtioFileSystemDeviceConfiguration::alloc(),
                &NSString::from_str(&s.tag),
            );
            let share: &VZDirectoryShare = &share;
            device.setShare(Some(share));
            shares.push(device.into_super());
        }
        config.setDirectorySharingDevices(&NSArray::from_retained_slice(&shares));

        config.setSocketDevices(&NSArray::from_retained_slice(&[
            VZVirtioSocketDeviceConfiguration::new().into_super(),
        ]));
        config.setEntropyDevices(&NSArray::from_retained_slice(&[
            VZVirtioEntropyDeviceConfiguration::new().into_super(),
        ]));
        config.setNetworkDevices(&NSArray::new());

        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&plan.console_log)
            .map_err(|e| format!("console log: {e}"))?;
        let log = VZFileSerialPortAttachment::initWithURL_append_error(
            VZFileSerialPortAttachment::alloc(),
            &url(&plan.console_log),
            true,
        )
        .map_err(err)?;
        let console = VZVirtioConsoleDeviceSerialPortConfiguration::new();
        let log: &VZSerialPortAttachment = &log;
        console.setAttachment(Some(log));
        config.setSerialPorts(&NSArray::from_retained_slice(&[console.into_super()]));

        config.validateWithError().map_err(err)?;
        Ok(config)
    }
}

pub struct VzBackend {
    capabilities: Capabilities,
    machines: Mutex<BTreeMap<CellId, std::sync::Arc<Machine>>>,
}

impl Default for VzBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl VzBackend {
    pub fn new() -> Self {
        // SAFETY: a class property with no preconditions.
        let supported = unsafe { VZVirtualMachine::isSupported() };
        let sonoma = NSProcessInfo::processInfo().isOperatingSystemAtLeastVersion(
            NSOperatingSystemVersion {
                majorVersion: 14,
                minorVersion: 0,
                patchVersion: 0,
            },
        );
        let host = crate::host_capabilities();
        let capabilities = if supported {
            Capabilities {
                snapshots: host.snapshots && sonoma,
                ..host
            }
        } else {
            Capabilities::default()
        };
        Self {
            capabilities,
            machines: Mutex::new(BTreeMap::new()),
        }
    }

    fn machine(&self, id: &CellId) -> Result<std::sync::Arc<Machine>, CellError> {
        self.machines
            .lock()
            .unwrap()
            .get(id)
            .cloned()
            .ok_or_else(|| CellError::NotFound(id.clone()))
    }

    fn snapshots(&self) -> Result<(), CellError> {
        if self.capabilities.snapshots {
            Ok(())
        } else {
            Err(CellError::Unsupported(
                "snapshots need Apple silicon and macOS 14".into(),
            ))
        }
    }
}

#[async_trait]
impl Backend for VzBackend {
    fn capabilities(&self) -> Capabilities {
        self.capabilities
    }

    async fn create(&self, id: &CellId, plan: &MachinePlan) -> Result<(), CellError> {
        if self.capabilities == Capabilities::default() {
            return Err(CellError::Unsupported(
                "this Mac cannot run virtual machines".into(),
            ));
        }
        let queue = DispatchQueue::new(&format!("cell.{}", id.0), None);
        let plan = plan.clone();
        let mut made: Option<Result<Vm, String>> = None;
        queue.exec_sync(|| {
            // SAFETY: the configuration is built and the machine created on
            // the queue the machine will use for every later call.
            made = Some(unsafe {
                configure(&plan).map(|config| {
                    Vm(VZVirtualMachine::initWithConfiguration_queue(
                        VZVirtualMachine::alloc(),
                        &config,
                        &queue,
                    ))
                })
            });
        });
        let vm = made
            .unwrap_or_else(|| Err("the queue did not run".into()))
            .map_err(CellError::Driver)?;
        self.machines
            .lock()
            .unwrap()
            .insert(id.clone(), std::sync::Arc::new(Machine { vm, queue }));
        Ok(())
    }

    async fn start(&self, id: &CellId) -> Result<(), CellError> {
        self.machine(id)?
            // SAFETY: on the machine's queue (see `Machine::run`).
            .run(|vm, reply| unsafe { vm.startWithCompletionHandler(&reply.block()) })
            .await
    }

    async fn stop(&self, id: &CellId) -> Result<(), CellError> {
        self.machine(id)?
            // SAFETY: on the machine's queue.
            .run(|vm, reply| unsafe {
                if vm.canStop() {
                    vm.stopWithCompletionHandler(&reply.block())
                } else {
                    reply.send(Ok(()))
                }
            })
            .await
    }

    async fn save(&self, id: &CellId, path: &Path) -> Result<(), CellError> {
        self.snapshots()?;
        let machine = self.machine(id)?;
        // SAFETY: on the machine's queue.
        machine
            .run(|vm, reply| unsafe { vm.pauseWithCompletionHandler(&reply.block()) })
            .await?;
        let state = url(path);
        let state = SendUrl(state);
        // SAFETY: on the machine's queue; the machine is paused.
        machine
            .run(move |vm, reply| unsafe {
                let state = state;
                vm.saveMachineStateToURL_completionHandler(&state.0, &reply.block())
            })
            .await
    }

    async fn resume(&self, id: &CellId) -> Result<(), CellError> {
        self.machine(id)?
            // SAFETY: on the machine's queue.
            .run(|vm, reply| unsafe { vm.resumeWithCompletionHandler(&reply.block()) })
            .await
    }

    async fn restore(&self, id: &CellId, path: &Path) -> Result<(), CellError> {
        self.snapshots()?;
        let machine = self.machine(id)?;
        let state = SendUrl(url(path));
        // SAFETY: on the machine's queue; a freshly created machine is stopped.
        machine
            .run(move |vm, reply| unsafe {
                let state = state;
                vm.restoreMachineStateFromURL_completionHandler(&state.0, &reply.block())
            })
            .await?;
        self.resume(id).await
    }

    async fn connect(&self, id: &CellId, port: u32) -> Result<Wire, CellError> {
        let fd: OwnedFd = self
            .machine(id)?
            .run(move |vm, reply| {
                // SAFETY: on the machine's queue.
                let device = unsafe { vm.socketDevices() }
                    .firstObject()
                    .and_then(|d| d.downcast::<VZVirtioSocketDevice>().ok());
                let Some(device) = device else {
                    return reply.send(Err("the machine has no socket device".into()));
                };
                let block = RcBlock::new(
                    move |conn: *mut VZVirtioSocketConnection, err: *mut NSError| {
                        // SAFETY: the framework passes nil or objects valid
                        // for the duration of the call.
                        let result = match unsafe { (conn.as_ref(), err.as_ref()) } {
                            (_, Some(e)) => Err(describe(e)),
                            (None, None) => Err("no connection".into()),
                            // SAFETY: the descriptor is open while the
                            // connection lives; it is duplicated before the
                            // connection is released and closes its own.
                            (Some(c), None) => {
                                unsafe { BorrowedFd::borrow_raw(c.fileDescriptor()) }
                                    .try_clone_to_owned()
                                    .map_err(|e| format!("duplicate the wire: {e}"))
                            }
                        };
                        reply.send(result);
                    },
                );
                // SAFETY: on the machine's queue.
                unsafe { device.connectToPort_completionHandler(port, &block) }
            })
            .await?;
        let stream = std::os::unix::net::UnixStream::from(fd);
        stream
            .set_nonblocking(true)
            .map_err(|e| CellError::Driver(format!("wire: {e}")))?;
        let stream = tokio::net::UnixStream::from_std(stream)
            .map_err(|e| CellError::Driver(format!("wire: {e}")))?;
        let (from_cell, to_cell) = stream.into_split();
        Ok(Wire {
            to_cell: Box::new(to_cell),
            from_cell: Box::new(from_cell),
        })
    }

    async fn destroy(&self, id: &CellId) -> Result<(), CellError> {
        let Some(machine) = self.machines.lock().unwrap().get(id).cloned() else {
            return Ok(());
        };
        // SAFETY: on the machine's queue.
        let running = machine
            .run(|vm, reply| {
                reply.send(Ok(unsafe { vm.state() } != VZVirtualMachineState::Stopped))
            })
            .await?;
        if running {
            self.stop(id).await?;
        }
        self.machines.lock().unwrap().remove(id);
        Ok(())
    }
}

/// A file URL handed to the machine's queue.
struct SendUrl(Retained<NSURL>);

// SAFETY: an immutable file URL; NSURL is safe to use from any thread.
unsafe impl Send for SendUrl {}
