//! A versioned pack of clip blocks. Each block contains a frame count, end offsets
//! and local PNG patches. The lower half of a patch stores blend and actor masks.

use image::{GrayImage, RgbaImage};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom, Write},
    path::Path,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
};

pub const PATCH_CANVAS_WIDTH: u32 = 492;
pub const PATCH_CANVAS_HEIGHT: u32 = 600;
pub const ASSET: &str = "elochka-squirrel-v1.pack";
pub const NAME: &str = "Лесные визиты";
const MAGIC: &[u8; 8] = b"ELOVIS1\0";
const MAX_PACK: usize = 512 * 1024 * 1024;
const MAX_PATCH: u64 = 2 * 1024 * 1024;
pub const FULL_SIZE: usize = 417_831_594;
const FULL_SHA256: &str = "0a4c3b0fc63de21bc1a785b2ce810a362c1275e386b406f50fd36a1cfcbe3e52";
const FULL_FRAMES: [usize; 28] = [
    212, 205, 214, 220, 194, 217, 85, 138, 171, 12, 248, 10, 242, 77, 242, 65, 104, 242, 10, 249,
    284, 167, 223, 242, 6, 247, 249, 174,
];

pub struct Patch {
    pub origin: (u32, u32),
    pub tree: RgbaImage,
    pub mask: GrayImage,
    pub blend: GrayImage,
}

pub struct Pack {
    file: File,
    clips: Vec<Vec<u64>>,
    full: bool,
}

impl Pack {
    pub fn open(path: &Path) -> io::Result<Self> {
        let mut file = File::open(path)?;
        let size = file.metadata()?.len();
        let invalid = || io::Error::new(io::ErrorKind::InvalidData, "Повреждён пакет белочки");
        let mut magic = [0; 8];
        file.read_exact(&mut magic)?;
        let count = read_word(&mut file)?;
        if &magic != MAGIC || !(1..=64).contains(&count) || size > MAX_PACK as u64 {
            return Err(invalid());
        }
        let mut clips = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let block_bytes = read_word(&mut file)?;
            let begin = file.stream_position()?;
            let end = begin + block_bytes;
            let frames = read_word(&mut file)?;
            let data = begin + 4 * (frames + 1);
            if !(3..=4096).contains(&frames) || end > size || data > end {
                return Err(invalid());
            }
            let mut offsets = Vec::with_capacity(frames as usize + 1);
            offsets.push(data);
            let mut previous = data;
            for _ in 0..frames {
                let offset = data + read_word(&mut file)?;
                if offset < previous || offset > end || offset - previous > MAX_PATCH {
                    return Err(invalid());
                }
                offsets.push(offset);
                previous = offset;
            }
            if previous != end
                || offsets[0] != offsets[1]
                || offsets[offsets.len() - 2] != end
                || end == data
            {
                return Err(invalid());
            }
            file.seek(SeekFrom::Start(end))?;
            clips.push(offsets);
        }
        if file.stream_position()? != size {
            return Err(invalid());
        }
        let full = size == FULL_SIZE as u64
            && clips
                .iter()
                .map(|offsets| offsets.len() - 1)
                .eq(FULL_FRAMES);
        Ok(Self { file, clips, full })
    }

    pub fn is_full(&self) -> bool {
        self.full
    }

    #[cfg(test)]
    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    #[cfg(test)]
    pub fn frame_count(&self, clip: usize) -> usize {
        self.clips[clip].len() - 1
    }

    pub fn decode(&mut self, frame: Frame) -> Option<Patch> {
        let offsets = self.clips.get(frame.clip)?;
        let start = *offsets.get(frame.index)?;
        let end = *offsets.get(frame.index.checked_add(1)?)?;
        if frame.fade == 0 || start == end {
            return None;
        }
        let mut bytes = vec![0; (end - start) as usize];
        self.file.seek(SeekFrom::Start(start)).ok()?;
        self.file.read_exact(&mut bytes).ok()?;
        decode_patch(&bytes)
    }
}

fn read_word(file: &mut File) -> io::Result<u64> {
    let mut bytes = [0; 4];
    file.read_exact(&mut bytes)?;
    Ok(u32::from_le_bytes(bytes).into())
}

#[derive(Default)]
pub struct Transfer {
    received: AtomicUsize,
    cancelled: AtomicBool,
}

impl Transfer {
    pub fn received(&self) -> usize {
        self.received.load(Relaxed)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Relaxed);
    }

    fn check(&self) -> io::Result<()> {
        if self.cancelled.load(Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "Установка отменена.",
            ));
        }
        Ok(())
    }

    fn report(&self, received: usize) -> io::Result<()> {
        self.check()?;
        self.received.store(received, Relaxed);
        Ok(())
    }
}

pub fn install(path: &Path, source: Option<&Path>, transfer: &Transfer) -> io::Result<()> {
    install_from(path, true, |file| {
        if let Some(source) = source {
            let mut input = File::open(source)?;
            if input.metadata()?.len() != FULL_SIZE as u64 {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Неверный размер пакета.",
                ));
            }
            let mut received = 0;
            let mut buffer = [0; 128 * 1024];
            while received < FULL_SIZE {
                transfer.check()?;
                let count = buffer.len().min(FULL_SIZE - received);
                let read = input.read(&mut buffer[..count])?;
                if read == 0 {
                    return Err(io::Error::new(
                        io::ErrorKind::UnexpectedEof,
                        "Пакет прочитан не целиком.",
                    ));
                }
                file.write_all(&buffer[..read])?;
                received += read;
                transfer.report(received)?;
            }
        } else {
            crate::updates::download_companion(ASSET, FULL_SIZE, FULL_SHA256, file, |received| {
                transfer.report(received)
            })?;
        }
        crate::updates::verify_companion(file, FULL_SHA256)?;
        transfer.check()
    })
}

pub fn remove_staging(path: &Path) {
    let _ = fs::remove_file(path.with_extension("pack.tmp"));
}

#[cfg(test)]
fn install_payload(path: &Path, bytes: &[u8]) -> io::Result<()> {
    install_from(path, false, |file| file.write_all(bytes))
}

fn install_from(
    path: &Path,
    require_full: bool,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let staging = path.with_extension("pack.tmp");
    let result = (|| {
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&staging)?;
        write(&mut file)?;
        file.sync_all()?;
        drop(file);
        let pack = Pack::open(&staging)?;
        if require_full && !pack.is_full() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Неверная версия пакета белочки.",
            ));
        }
        drop(pack);
        fs::rename(&staging, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(staging);
    }
    result
}

fn decode_patch(data: &[u8]) -> Option<Patch> {
    let x = u32::from(u16::from_le_bytes(data.get(0..2)?.try_into().ok()?));
    let y = u32::from(u16::from_le_bytes(data.get(2..4)?.try_into().ok()?));
    let png = data.get(4..)?;
    let w = u32::from_be_bytes(png.get(16..20)?.try_into().ok()?);
    let h = u32::from_be_bytes(png.get(20..24)?.try_into().ok()?);
    if w == 0
        || h == 0
        || h % 2 != 0
        || w > PATCH_CANVAS_WIDTH.saturating_sub(x)
        || h / 2 > PATCH_CANVAS_HEIGHT.saturating_sub(y)
    {
        return None;
    }
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let width = image.width();
    let height = image.height() / 2;
    let mask = GrayImage::from_fn(width, height, |x, y| {
        image::Luma([image[(x, y + height)][3]])
    });
    let blend = GrayImage::from_fn(width, height, |x, y| {
        image::Luma([image[(x, y + height)][0]])
    });
    let mut pixels = image.into_raw();
    pixels.truncate((width * height * 4) as usize);
    Some(Patch {
        origin: (x, y),
        tree: RgbaImage::from_raw(width, height, pixels)?,
        mask,
        blend,
    })
}

#[derive(Clone, Copy)]
pub struct Frame {
    pub clip: usize,
    pub index: usize,
    pub fade: u8,
}

#[cfg(test)]
pub struct Fixture {
    pub path: std::path::PathBuf,
}

#[cfg(test)]
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
pub fn test_pack(clips: u32, frames: u32) -> Fixture {
    use image::{DynamicImage, ImageFormat, Rgba};
    use std::{
        io::Cursor,
        sync::atomic::{AtomicU32, Ordering},
    };
    static NEXT: AtomicU32 = AtomicU32::new(0);

    let mut patch = Cursor::new([150u16.to_le_bytes(), 240u16.to_le_bytes()].concat());
    patch.set_position(4);
    let png = RgbaImage::from_fn(72, 96, |_, y| {
        if y < 48 {
            Rgba([200, 150, 100, 255])
        } else {
            Rgba([255, 0, 0, 255])
        }
    });
    DynamicImage::ImageRgba8(png)
        .write_to(&mut patch, ImageFormat::Png)
        .unwrap();
    let patch = patch.into_inner();
    let active = frames - 2;
    let length = patch.len() as u32;
    let mut file = MAGIC.to_vec();
    file.extend(clips.to_le_bytes());
    for _ in 0..clips {
        file.extend((4 * (frames + 1) + active * length).to_le_bytes());
        file.extend(frames.to_le_bytes());
        for i in 0..frames {
            file.extend((i.min(active) * length).to_le_bytes());
        }
        for _ in 0..active {
            file.extend(&patch);
        }
    }
    let path = std::env::temp_dir().join(format!(
        "elochka-test-pack-{}-{}.pack",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    fs::write(&path, file).unwrap();
    Fixture { path }
}

#[cfg(test)]
#[test]
fn rejects_truncated_pack_before_playback() {
    let fixture = test_pack(1, 4);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .open(&fixture.path)
        .unwrap();
    file.set_len(file.metadata().unwrap().len() - 1).unwrap();
    assert!(Pack::open(&fixture.path).is_err());
}

#[cfg(test)]
#[test]
fn failed_install_preserves_the_previous_pack() {
    let source = test_pack(3, 5);
    let target = test_pack(1, 4);
    let bytes = fs::read(&source.path).unwrap();

    assert!(install_payload(&target.path, &bytes[..bytes.len() - 1]).is_err());
    assert_eq!(Pack::open(&target.path).unwrap().clip_count(), 1);
    assert!(!target.path.with_extension("pack.tmp").exists());
    assert!(
        install_from(&target.path, true, |file| {
            use std::io::Write;
            file.write_all(&bytes[..100])?;
            Err(io::Error::new(
                io::ErrorKind::ConnectionReset,
                "interrupted",
            ))
        })
        .is_err()
    );
    assert!(!target.path.with_extension("pack.tmp").exists());
    assert_eq!(Pack::open(&target.path).unwrap().clip_count(), 1);

    install_payload(&target.path, &bytes).unwrap();
    assert_eq!(Pack::open(&target.path).unwrap().clip_count(), 3);
}

#[cfg(test)]
#[test]
fn supplied_full_pack_decodes_actor_masks() {
    let Some(path) = std::env::var_os("ELOCHKA_TEST_PACK") else {
        return;
    };
    let mut pack = Pack::open(Path::new(&path)).unwrap();
    assert!(pack.is_full());
    for (clip, index) in [(8, 129), (17, 134), (23, 131), (22, 130)] {
        let patch = pack
            .decode(Frame {
                clip,
                index,
                fade: 255,
            })
            .unwrap();
        assert!(patch.mask.pixels().any(|pixel| pixel[0] >= 128));
    }
}
