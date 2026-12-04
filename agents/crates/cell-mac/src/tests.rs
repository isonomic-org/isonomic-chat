// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: AGPL-3.0-or-later

//! The driver's rules over a fake backend: no machine, real files in a
//! temporary directory.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use cell::{
    Capabilities, CellDriver, CellError, CellId, CellSpec, CellState, Image, Mount, Resources,
    Volume, Wire,
};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncBufReadExt, BufReader, DuplexStream};

use crate::*;

#[derive(Default)]
struct FakeBackend {
    snapshots: bool,
    calls: Mutex<Vec<String>>,
    guests: Mutex<Vec<DuplexStream>>,
}

impl FakeBackend {
    fn log(&self, what: &str, id: &CellId) {
        self.calls.lock().unwrap().push(format!("{what} {}", id.0));
    }
    fn calls(&self) -> Vec<String> {
        let calls = self.calls.lock().unwrap();
        calls
            .iter()
            .map(|c| c.split(' ').next().unwrap().to_owned())
            .collect()
    }
}

#[async_trait]
impl Backend for FakeBackend {
    fn capabilities(&self) -> Capabilities {
        Capabilities {
            snapshots: self.snapshots,
            shared_folders: true,
            persistent_volumes: true,
            x86_translation: false,
        }
    }
    async fn create(&self, id: &CellId, _: &MachinePlan) -> Result<(), CellError> {
        self.log("create", id);
        Ok(())
    }
    async fn start(&self, id: &CellId) -> Result<(), CellError> {
        self.log("start", id);
        Ok(())
    }
    async fn stop(&self, id: &CellId) -> Result<(), CellError> {
        self.log("stop", id);
        Ok(())
    }
    async fn save(&self, id: &CellId, path: &Path) -> Result<(), CellError> {
        self.log("save", id);
        std::fs::write(path, b"state").map_err(|e| CellError::Driver(e.to_string()))
    }
    async fn resume(&self, id: &CellId) -> Result<(), CellError> {
        self.log("resume", id);
        Ok(())
    }
    async fn restore(&self, id: &CellId, path: &Path) -> Result<(), CellError> {
        self.log("restore", id);
        assert_eq!(std::fs::read(path).unwrap(), b"state");
        Ok(())
    }
    async fn connect(&self, id: &CellId, port: u32) -> Result<Wire, CellError> {
        self.log("connect", id);
        assert_eq!(port, WIRE_PORT);
        let (host, guest) = tokio::io::duplex(4096);
        self.guests.lock().unwrap().push(guest);
        let (r, w) = tokio::io::split(host);
        Ok(Wire {
            to_cell: Box::new(w),
            from_cell: Box::new(r),
        })
    }
    async fn destroy(&self, id: &CellId) -> Result<(), CellError> {
        self.log("destroy", id);
        Ok(())
    }
}

const IMAGE: &[u8] = b"root filesystem";

struct FakeFetch {
    bytes: &'static [u8],
    count: AtomicUsize,
}

#[async_trait]
impl Fetch for FakeFetch {
    async fn fetch(&self, _: &Image, dest: &Path) -> Result<(), CellError> {
        self.count.fetch_add(1, Ordering::Relaxed);
        std::fs::write(dest, self.bytes).map_err(|e| CellError::Driver(e.to_string()))
    }
}

fn digest(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("sha256:{hex}")
}

struct Rig {
    _dir: tempfile::TempDir,
    root: std::path::PathBuf,
    backend: Arc<FakeBackend>,
    fetch: Arc<FakeFetch>,
    driver: MacDriver,
}

fn rig(snapshots: bool, bytes: &'static [u8]) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    let backend = Arc::new(FakeBackend {
        snapshots,
        ..Default::default()
    });
    let fetch = Arc::new(FakeFetch {
        bytes,
        count: AtomicUsize::new(0),
    });
    let driver = MacDriver::new(
        backend.clone(),
        BootKit::new(root.join("kernel"), None),
        Layout::under(&root),
        fetch.clone(),
    );
    Rig {
        _dir: dir,
        root,
        backend,
        fetch,
        driver,
    }
}

fn spec() -> CellSpec {
    CellSpec {
        image: Image {
            name: "worker-base".into(),
            digest: digest(IMAGE),
        },
        resources: Resources::default(),
        volumes: vec![Volume {
            name: "home".into(),
            size_mib: 64,
            guest_path: "/home/worker".into(),
        }],
        mounts: vec![],
        install: vec!["ripgrep".into(), "python3=3.12.1-1".into()],
        env: [("LANG".to_string(), "C.UTF-8".to_string())].into(),
    }
}

#[tokio::test]
async fn lifecycle_is_idempotent_and_volumes_survive() {
    let r = rig(false, IMAGE);
    let id = r.driver.create(spec()).await.unwrap();
    let id2 = r.driver.create(spec()).await.unwrap();
    assert_eq!(
        r.fetch.count.load(Ordering::Relaxed),
        1,
        "image fetched once"
    );
    assert_ne!(id, id2);

    // Stopping a machine that never ran is already its target state.
    r.driver.stop(&id).await.unwrap();
    assert_eq!(r.driver.state(&id).await.unwrap(), CellState::Created);
    r.driver.start(&id).await.unwrap();
    r.driver.start(&id).await.unwrap();
    r.driver.stop(&id).await.unwrap();
    r.driver.stop(&id).await.unwrap();
    assert_eq!(r.driver.state(&id).await.unwrap(), CellState::Stopped);
    r.driver.start(&id).await.unwrap();

    let plan = r.driver.plan(&id).unwrap();
    let root_disk = plan.disks[0].path.clone();
    assert_eq!(std::fs::read(&root_disk).unwrap(), IMAGE);
    let volume = plan.disks[1].path.clone();
    assert_eq!(std::fs::metadata(&volume).unwrap().len(), 64 * 1024 * 1024);

    r.driver.remove(&id).await.unwrap();
    r.driver.remove(&id).await.unwrap();
    assert_eq!(r.driver.state(&id).await, Err(CellError::NotFound(id)));
    assert!(!root_disk.exists(), "the cell's disk goes with it");
    assert!(volume.exists(), "persistent volumes survive");
    assert_eq!(
        r.backend.calls(),
        [
            "create", "create", "start", "stop", "start", "destroy", "destroy"
        ]
    );
}

#[tokio::test]
async fn a_wrong_digest_is_refused_and_not_kept() {
    let r = rig(false, b"tampered");
    let err = r.driver.create(spec()).await.unwrap_err();
    assert!(matches!(err, CellError::MissingImage(_)), "{err:?}");
    assert!(r.backend.calls().is_empty());
    let left: Vec<_> = std::fs::read_dir(r.root.join("images")).unwrap().collect();
    assert!(left.is_empty(), "nothing unverified stays in the store");
    let cells: Vec<_> = std::fs::read_dir(r.root.join("cells")).unwrap().collect();
    assert!(cells.is_empty());
}

#[tokio::test]
async fn attach_needs_a_running_cell_and_sends_the_launch_line() {
    let r = rig(false, IMAGE);
    let id = r.driver.create(spec()).await.unwrap();
    let argv = vec!["/opt/worker/bin/worker".to_string(), "acp".to_string()];
    let err = r.driver.attach(&id, &argv).await.err().unwrap();
    assert_eq!(
        err,
        CellError::WrongState(id.clone(), CellState::Created, CellState::Running)
    );
    r.driver.start(&id).await.unwrap();
    let _wire = r.driver.attach(&id, &argv).await.unwrap();
    let guest = r.backend.guests.lock().unwrap().pop().unwrap();
    let mut line = String::new();
    BufReader::new(guest).read_line(&mut line).await.unwrap();
    let launch: serde_json::Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        launch,
        serde_json::json!({"argv": argv, "env": {"LANG": "C.UTF-8"}})
    );
}

#[tokio::test]
async fn snapshots_only_where_the_host_has_them() {
    let r = rig(false, IMAGE);
    let id = r.driver.create(spec()).await.unwrap();
    r.driver.start(&id).await.unwrap();
    assert!(matches!(
        r.driver.snapshot(&id).await,
        Err(CellError::Unsupported(_))
    ));
    assert!(matches!(
        r.driver.restore(&cell::SnapshotId("snap-1".into())).await,
        Err(CellError::Unsupported(_))
    ));
}

#[tokio::test]
async fn snapshot_and_restore_on_a_capable_host() {
    let r = rig(true, IMAGE);
    let id = r.driver.create(spec()).await.unwrap();
    assert!(matches!(
        r.driver.snapshot(&id).await,
        Err(CellError::WrongState(..))
    ));
    r.driver.start(&id).await.unwrap();
    let snap = r.driver.snapshot(&id).await.unwrap();
    r.driver.remove(&id).await.unwrap();
    let back = r.driver.restore(&snap).await.unwrap();
    assert_eq!(r.driver.state(&back).await.unwrap(), CellState::Running);
    let plan = r.driver.plan(&back).unwrap();
    assert_eq!(std::fs::read(&plan.disks[0].path).unwrap(), IMAGE);
    assert_eq!(
        r.backend.calls(),
        [
            "create", "start", "save", "resume", "destroy", "create", "restore"
        ]
    );
    assert!(matches!(
        r.driver.restore(&cell::SnapshotId("../x".into())).await,
        Err(CellError::Driver(_))
    ));
}

#[test]
fn the_plan_has_one_wire_no_network_and_honours_read_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = spec();
    s.mounts = vec![
        Mount {
            host_path: dir.path().display().to_string(),
            guest_path: "/work/src".into(),
            read_only: true,
        },
        Mount {
            host_path: dir.path().display().to_string(),
            guest_path: "/work/out".into(),
            read_only: false,
        },
    ];
    let volumes = [dir.path().join("home.img")];
    let plan = MachinePlan::build(
        &s,
        &BootKit::new("/kernel", None),
        plan::Prepared {
            root_disk: &dir.path().join("root.img"),
            volume_disks: &volumes,
            console_log: &dir.path().join("console.log"),
        },
    )
    .unwrap();
    assert_eq!(plan.wire_port, WIRE_PORT);
    assert_eq!(plan.memory_bytes, 2048 * 1024 * 1024);
    assert_eq!(
        plan.shares.iter().map(|s| s.read_only).collect::<Vec<_>>(),
        [true, false]
    );
    assert_eq!(
        plan.cmdline,
        "console=hvc0 root=/dev/vda rw isonomic.wire=7000 isonomic.volumes=vol0:/home/worker \
         isonomic.mounts=share0:/work/src:ro,share1:/work/out:rw \
         isonomic.install=ripgrep,python3=3.12.1-1"
    );
}

#[tokio::test]
async fn first_boot_installs_cannot_inject() {
    for bad in ["x; rm -rf /", "a b", "$(id)", "-o", "", "pkg=1 2", "a\nb"] {
        assert!(plan::package(bad).is_err(), "{bad:?}");
    }
    for bad in ["relative", "/a/../b", "/a b", "/a,b", "/a:b", "/"] {
        assert!(plan::guest_path(bad).is_err(), "{bad:?}");
    }
    let r = rig(false, IMAGE);
    let mut s = spec();
    s.install = vec!["curl; reboot".into()];
    assert!(r.driver.create(s).await.is_err());
    assert_eq!(
        r.fetch.count.load(Ordering::Relaxed),
        0,
        "checked before fetching"
    );
}

#[test]
fn a_volume_grows_but_never_shrinks() {
    let dir = tempfile::tempdir().unwrap();
    let store = VolumeStore::new(dir.path());
    let mut v = Volume {
        name: "cache".into(),
        size_mib: 2,
        guest_path: "/cache".into(),
    };
    let path = store.ensure(&v).unwrap();
    std::fs::write(&path, b"data").unwrap();
    store.ensure(&v).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 2 * 1024 * 1024);
    assert_eq!(
        &std::fs::read(&path).unwrap()[..4],
        b"data",
        "existing data kept"
    );
    v.size_mib = 1;
    store.ensure(&v).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 2 * 1024 * 1024);
    v.size_mib = 3;
    store.ensure(&v).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 3 * 1024 * 1024);
    v.name = "../escape".into();
    assert!(store.ensure(&v).is_err());
}

#[test]
fn snapshots_only_on_apple_silicon() {
    let caps = host_capabilities();
    assert_eq!(
        caps.snapshots,
        cfg!(all(target_os = "macos", target_arch = "aarch64"))
    );
}
