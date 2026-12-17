//! A picture's subject found, for Remove background to leave all else
//! of it as cloth (see [`crate::photo`]).
//!
//! On a Mac from macOS 14 on it's the Mac's own Vision that finds it
//! (its foreground mask), with nothing to download. Elsewhere (Windows,
//! Linux, a Mac before 14, or where Vision can't) it's a segmentation
//! model, BiRefNet, its authors' own file: downloaded once at the
//! person's asking into the app's own folder, kept only when it's the
//! file whose check sum is pinned here, checked again each time before
//! it's used, and run with tract, in Rust alone, so there's no library
//! to ship with the app and nothing of the file is ever run but by
//! tract. It's run here, not in the engine, which reads no files and
//! downloads nothing (and an iPad app built on the engine has no use
//! for tract).
//!
//! What's done to the picture before and after (made the model's input,
//! its answer made a matte, the matte cleaned, the picture cut out) is
//! the engine's: `raster::Matte`.

use crate::install::{self, Progress};
use crate::settings::Settings;
use broidy_engine::raster::{Matte, Raster, model_input};
use sha2::{Digest as _, Sha256};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

/// A segmentation model the subject is found with: its file, where it's
/// from, how large it is and its check sum; and how a picture is given
/// to it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Model {
    /// What it's called, where that's said.
    pub name: &'static str,
    /// Its file's name, as it's kept.
    pub file: &'static str,
    /// Where it's downloaded from: its authors' own release, that file.
    pub url: &'static str,
    /// Where that is, as it's said.
    pub from: &'static str,
    /// Its bytes, and their check sum (SHA-256, in hex).
    pub size: u64,
    pub sha256: &'static str,
    /// It's given a picture this many pixels a side, each color less
    /// its mean and over its deviation.
    pub side: usize,
    pub mean: [f32; 3],
    pub deviation: [f32; 3],
}

/// BiRefNet (Bilateral Reference for High-Resolution Dichotomous Image
/// Segmentation, Zheng Peng and others, MIT License), as its authors
/// release it in ONNX: the general model on the lighter Swin Tiny
/// backbone, which finds the subject of any picture (a person, a pet,
/// a thing) at 1024 pixels a side.
pub const BIREFNET: Model = Model {
    name: "BiRefNet",
    file: "BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx",
    url: "https://github.com/ZhengPeng7/BiRefNet/releases/download/v1/BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx",
    from: "github.com/ZhengPeng7/BiRefNet",
    size: 224_005_088,
    sha256: "5600024376f572a557870a5eb0afb1e5961636bef4e1e22132025467d0f03333",
    side: 1024,
    mean: [0.485, 0.456, 0.406],
    deviation: [0.229, 0.224, 0.225],
};

/// The most pixels a side of the picture handed to the Mac's Vision:
/// its mask comes back as large.
#[cfg(target_os = "macos")]
const FOR_VISION: u32 = 1536;

/// Why a subject wasn't found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Lost {
    /// The model isn't there to run: it's to be downloaded first.
    NoModel,
    /// What came, or what was kept, isn't the model: it isn't kept.
    Damaged,
    /// The download was given up.
    Stopped,
    /// It couldn't be downloaded.
    Unreached,
    /// It couldn't be kept (there's no folder of the app's own, or it
    /// couldn't be written there): why.
    Unkept(String),
    /// The model, or the system, couldn't find it: why.
    Failed(String),
}

/// What downloads a model's file into a file: the app's own ([`fetch`]),
/// or the tests'. What it answers with is the check sum of what it
/// wrote (SHA-256, in hex).
pub type Fetch = fn(&Model, &Path, &Progress) -> Result<String, Lost>;

/// How a subject is found: the app's own ways ([`Means::of`]), or a
/// test's.
#[derive(Clone, Debug)]
pub struct Means {
    /// The folder the model is kept in: none, where the app keeps
    /// nothing of its own.
    pub folder: Option<PathBuf>,
    pub model: Model,
    /// The system's own way, where there is one (the Mac's Vision, from
    /// macOS 14 on): what it found, all background where it found no
    /// subject; none, where there's no such way or it couldn't look.
    pub system: fn(&Raster) -> Option<Matte>,
    pub fetch: Fetch,
    /// Runs the model (its file's bytes, checked) on a picture: its
    /// answer, a matte over the whole picture.
    pub run: fn(&Model, &[u8], &Raster) -> Result<Matte, String>,
}

/// The folder models are kept in, among the app's own files: none,
/// where its settings are kept nowhere.
pub fn folder(settings: &Settings) -> Option<PathBuf> {
    Some(settings.folder()?.join("models"))
}

/// Bytes' check sum (SHA-256), in hex.
fn sum_of(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

impl Means {
    /// The app's own: the system's way where it has one, else BiRefNet,
    /// kept in the app's own folder.
    pub fn of(settings: &Settings) -> Means {
        Means {
            folder: folder(settings),
            model: BIREFNET,
            system,
            fetch,
            run,
        }
    }

    /// Where the model's file is kept.
    pub fn file(&self) -> Option<PathBuf> {
        Some(self.folder.as_ref()?.join(self.model.file))
    }

    /// The model's file, read and checked: none there, [`Lost::NoModel`];
    /// one that isn't the model (another check sum), [`Lost::Damaged`],
    /// and it's taken away, to be downloaded again.
    pub fn model_bytes(&self) -> Result<Vec<u8>, Lost> {
        let file = self.file().ok_or(Lost::NoModel)?;
        let Ok(bytes) = std::fs::read(&file) else {
            return Err(Lost::NoModel);
        };
        if bytes.len() as u64 != self.model.size || sum_of(&bytes) != self.model.sha256 {
            let _ = std::fs::remove_file(&file);
            return Err(Lost::Damaged);
        }
        Ok(bytes)
    }

    /// Downloads the model into its folder, keeping it only where it's
    /// the file pinned (its size and check sum): what isn't, or what
    /// was given up, is taken away. How far it is, and whether it's to
    /// be given up, is `progress`.
    pub fn download(&self, progress: &Progress) -> Result<(), Lost> {
        let (Some(folder), Some(file)) = (self.folder.as_ref(), self.file()) else {
            return Err(Lost::Unkept(std::io::ErrorKind::NotFound.to_string()));
        };
        std::fs::create_dir_all(folder).map_err(|why| Lost::Unkept(why.to_string()))?;
        // (One at a time: one given up takes away what it wrote before
        // the next writes there.)
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
        // (It comes in under another name, and is called the model's
        // only once it's been checked to be it.)
        let coming = folder.join(format!("{}.part", self.model.file));
        let came = (self.fetch)(&self.model, &coming, progress).and_then(|sum| {
            let size = std::fs::metadata(&coming).map_or(0, |came| came.len());
            match size == self.model.size && sum == self.model.sha256 {
                true => Ok(()),
                false => Err(Lost::Damaged),
            }
        });
        let kept = came.and_then(|()| std::fs::rename(&coming, &file).map_err(|why| Lost::Unkept(why.to_string())));
        if kept.is_err() {
            let _ = std::fs::remove_file(&coming);
        }
        kept
    }

    /// Finds a picture's subject: by the system's own way, where there
    /// is one; else by the model, where it's been downloaded (and is
    /// still the file it should be).
    pub fn find(&self, picture: &Raster) -> Result<Matte, Lost> {
        if let Some(found) = (self.system)(picture) {
            return Ok(found);
        }
        let bytes = self.model_bytes()?;
        (self.run)(&self.model, &bytes, picture).map_err(Lost::Failed)
    }
}

/// Downloads the model's file from its release.
fn fetch(model: &Model, into: &Path, progress: &Progress) -> Result<String, Lost> {
    // (No limit on the whole of it: a file of some hundreds of
    // megabytes takes what the connection takes. Each wait has one.)
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_recv_response(Some(Duration::from_secs(30)))
        .build()
        .into();
    let mut answer = agent.get(model.url).call().map_err(|_| Lost::Unreached)?;
    install::pour(&mut answer.body_mut().as_reader(), into, progress).map_err(|why| match why {
        install::Failure::Stopped => Lost::Stopped,
        install::Failure::NotPlaced(why) => Lost::Unkept(why),
        _ => Lost::Unreached,
    })
}

/// Runs the model on a picture, with tract: one at a time (each takes
/// some gigabytes while it runs).
fn run(model: &Model, bytes: &[u8], picture: &Raster) -> Result<Matte, String> {
    use tract_onnx::prelude::*;
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(|held| held.into_inner());
    let side = model.side;
    let input = model_input(picture, side, model.mean, model.deviation);
    let found = || -> TractResult<Matte> {
        let plan = (tract_onnx::onnx())
            .model_for_read(&mut std::io::Cursor::new(bytes))?
            .with_input_fact(0, f32::fact([1, 3, side, side]).into())?
            .into_optimized()?
            .into_runnable()?;
        let answer = plan.run(tvec!(Tensor::from_shape(&[1, 3, side, side], &input)?.into()))?;
        // (The last of its answers is the finest.)
        let last = answer.last().ok_or_else(|| TractError::msg("it gave no answer"))?;
        let values = last.to_plain_array_view::<f32>()?;
        let shape = values.shape().to_vec();
        let [.., h, w] = shape[..] else {
            return Err(TractError::msg("its answer isn't a picture"));
        };
        let logits: Vec<f32> = values.iter().copied().collect();
        Matte::from_logits(w, h, &logits).ok_or_else(|| TractError::msg("its answer isn't one mask"))
    };
    found().map_err(|why| why.to_string())
}

/// The system's own way of finding a subject: the Mac's Vision.
#[cfg(target_os = "macos")]
fn system(picture: &Raster) -> Option<Matte> {
    vision::foreground(picture)
}

/// Windows and Linux have none.
#[cfg(not(target_os = "macos"))]
fn system(_: &Raster) -> Option<Matte> {
    None
}

/// The Mac's Vision: its foreground mask, from macOS 14 on.
#[cfg(target_os = "macos")]
mod vision {
    use super::FOR_VISION;
    use broidy_engine::raster::{Matte, Raster};
    use objc2::AnyThread;
    use objc2::rc::Retained;
    use objc2::runtime::AnyClass;
    use objc2_core_video::{
        CVPixelBuffer, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow, CVPixelBufferGetHeight,
        CVPixelBufferGetPixelFormatType, CVPixelBufferGetWidth, CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags,
        CVPixelBufferUnlockBaseAddress, kCVPixelFormatType_OneComponent8, kCVPixelFormatType_OneComponent32Float,
        kCVReturnSuccess,
    };
    use objc2_foundation::{NSArray, NSData, NSDictionary};
    use objc2_vision::{VNGenerateForegroundInstanceMaskRequest, VNImageRequestHandler, VNRequest};

    /// The picture's foreground, as Vision finds it: all of what it
    /// takes for subjects, as one. All background, where it finds none;
    /// none, where the Mac hasn't the request (before macOS 14) or it
    /// couldn't be made.
    pub fn foreground(picture: &Raster) -> Option<Matte> {
        // (Before macOS 14 there's no such request to make.)
        AnyClass::get(c"VNGenerateForegroundInstanceMaskRequest")?;
        let file = picture.fitted(FOR_VISION).png();
        objc2::rc::autoreleasepool(|_| {
            let handler = VNImageRequestHandler::initWithData_options(
                VNImageRequestHandler::alloc(),
                &NSData::with_bytes(&file),
                &NSDictionary::new(),
            );
            // SAFETY: the class is there (looked for above), and a new
            // request needs nothing more.
            let request = unsafe { VNGenerateForegroundInstanceMaskRequest::new() };
            let asked: &VNRequest = &request;
            handler.performRequests_error(&NSArray::from_slice(&[asked])).ok()?;
            // SAFETY: the request was made, and its results are its own.
            let found = unsafe { request.results() };
            let Some(found) = found.and_then(|found| found.firstObject()) else {
                // (Made, and no subject in it.)
                return Matte::from_values(1, 1, vec![0.0]);
            };
            // SAFETY: of the request just made, by the handler it was
            // made with, every subject it found.
            let mask = unsafe {
                let all = found.allInstances();
                found.generateScaledMaskForImageForInstances_fromRequestHandler_error(&all, &handler)
            };
            let mask: Retained<CVPixelBuffer> = mask.ok()?;
            read(&mask)
        })
    }

    /// A mask's pixels as a matte: one part each, a share (0 to 1) or a
    /// byte.
    fn read(mask: &CVPixelBuffer) -> Option<Matte> {
        let (w, h) = (CVPixelBufferGetWidth(mask), CVPixelBufferGetHeight(mask));
        let format = CVPixelBufferGetPixelFormatType(mask);
        if ![kCVPixelFormatType_OneComponent32Float, kCVPixelFormatType_OneComponent8].contains(&format) {
            return None;
        }
        // SAFETY: locked to read, and read no further than its rows and
        // their pixels, each as its format has it.
        unsafe {
            if CVPixelBufferLockBaseAddress(mask, CVPixelBufferLockFlags::ReadOnly) != kCVReturnSuccess {
                return None;
            }
            let base = CVPixelBufferGetBaseAddress(mask).cast::<u8>();
            let row = CVPixelBufferGetBytesPerRow(mask);
            let mut values = Vec::with_capacity(w * h);
            if !base.is_null() {
                for y in 0..h {
                    let line = base.add(y * row);
                    for x in 0..w {
                        values.push(match format == kCVPixelFormatType_OneComponent8 {
                            true => f32::from(*line.add(x)) / 255.0,
                            false => line.add(x * 4).cast::<f32>().read_unaligned(),
                        });
                    }
                }
            }
            CVPixelBufferUnlockBaseAddress(mask, CVPixelBufferLockFlags::ReadOnly);
            Matte::from_values(w, h, values)
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use super::*;

    /// A model's file for the tests: these bytes, under this name.
    pub const BYTES: &[u8] = b"a model of a subject";

    pub fn model() -> Model {
        Model {
            name: "Tiny",
            file: "tiny.onnx",
            url: "https://example.invalid/tiny.onnx",
            from: "example.invalid",
            size: BYTES.len() as u64,
            sha256: "ad2817fe30d1d6a625cb229d156877fc9902c20eeecac31a69fe9f70b30916f0",
            ..BIREFNET
        }
    }

    /// Writes the model's own bytes.
    pub fn right(_: &Model, into: &Path, progress: &Progress) -> Result<String, Lost> {
        install::pour(&mut &BYTES[..], into, progress).map_err(|_| Lost::Unreached)
    }

    /// Writes other bytes.
    pub fn wrong(_: &Model, into: &Path, progress: &Progress) -> Result<String, Lost> {
        install::pour(&mut &b"not the model"[..], into, progress).map_err(|_| Lost::Unreached)
    }

    /// Writes some of it, and is given up.
    pub fn stopped(_: &Model, into: &Path, _: &Progress) -> Result<String, Lost> {
        std::fs::write(into, &BYTES[..4]).unwrap();
        Err(Lost::Stopped)
    }

    /// Finds the middle half of the picture, each way, where it's given
    /// the model's own bytes.
    pub fn middle(_: &Model, bytes: &[u8], _: &Raster) -> Result<Matte, String> {
        if bytes != BYTES {
            return Err("not the model".into());
        }
        let v = (0..16).map(|k| {
            if (1..3).contains(&(k % 4)) && (1..3).contains(&(k / 4)) {
                1.0
            } else {
                0.0
            }
        });
        Ok(Matte::from_values(4, 4, v.collect()).unwrap())
    }

    pub fn none(_: &Raster) -> Option<Matte> {
        None
    }

    /// Means with no system's way, the model kept in `folder`.
    pub fn means(folder: Option<PathBuf>, fetch: Fetch) -> Means {
        Means {
            folder,
            model: model(),
            system: none,
            fetch,
            run: middle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::testing::*;
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-subject-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn picture() -> Raster {
        Raster::from_fn(
            8,
            8,
            |x, _| if x < 4 { [10, 10, 10, 255] } else { [240, 240, 240, 255] },
        )
    }

    #[test]
    fn the_model_is_its_authors_own_release_pinned_by_its_size_and_check_sum() {
        let model = BIREFNET;
        assert!(
            model
                .url
                .starts_with("https://github.com/ZhengPeng7/BiRefNet/releases/download/")
        );
        assert!(model.url.ends_with(&format!("/{}", model.file)));
        assert!(model.url.contains(model.from));
        assert_eq!(model.sha256.len(), 64);
        assert!(
            model
                .sha256
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert!(model.size > 100_000_000);
        // The tests' own is pinned the same way.
        assert_eq!(sum_of(BYTES), testing::model().sha256);
        // It's kept among the app's own files, by its own name.
        let settings = Settings::kept_in(PathBuf::from("/kept/settings.json"));
        let means = Means::of(&settings);
        assert_eq!(means.folder, Some(PathBuf::from("/kept/models")));
        assert_eq!(means.file(), Some(PathBuf::from("/kept/models").join(model.file)));
        assert_eq!(Means::of(&Settings::default()).file(), None);
    }

    #[test]
    fn a_model_thats_not_there_is_asked_for_and_one_thats_not_the_model_is_refused() {
        let kept = folder("refused");
        let means = means(Some(kept.clone()), right);
        let file = means.file().unwrap();
        // Not there: it's to be downloaded, and the subject isn't found.
        assert_eq!(means.model_bytes(), Err(Lost::NoModel));
        assert_eq!(means.find(&picture()), Err(Lost::NoModel));
        // A file there that isn't the model is refused, and taken away.
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(&file, b"something else").unwrap();
        assert_eq!(means.find(&picture()), Err(Lost::Damaged));
        assert!(!file.exists());
        assert_eq!(means.model_bytes(), Err(Lost::NoModel));
        // Nor is one the same size with other bytes.
        std::fs::write(&file, b"a model of an object").unwrap();
        assert_eq!(means.model_bytes(), Err(Lost::Damaged));

        // What comes that isn't the model isn't kept, nor what's given up.
        for (fetch, lost) in [(wrong as Fetch, Lost::Damaged), (stopped, Lost::Stopped)] {
            let means = super::testing::means(Some(kept.clone()), fetch);
            assert_eq!(means.download(&Progress::default()), Err(lost));
            assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 0, "{:?}", fetch as usize);
        }
        // The model is kept, counted as it comes; and then the subject
        // is found with it.
        let progress = Progress::default();
        assert_eq!(means.download(&progress), Ok(()));
        assert_eq!(std::fs::read(&file).unwrap(), BYTES);
        assert_eq!(std::fs::read_dir(&kept).unwrap().count(), 1);
        assert_eq!(
            progress.come.load(std::sync::atomic::Ordering::Relaxed),
            BYTES.len() as u64
        );
        let found = means.find(&picture()).unwrap();
        assert_eq!((found.size(), found.share()), ((4, 4), 0.25));

        // With nowhere to keep it, it's said so.
        let nowhere = super::testing::means(None, right);
        assert_eq!(nowhere.find(&picture()), Err(Lost::NoModel));
        assert!(matches!(nowhere.download(&Progress::default()), Err(Lost::Unkept(_))));
        std::fs::remove_dir_all(kept).unwrap();
    }

    #[test]
    fn the_systems_own_way_finds_it_first_with_no_model_to_download() {
        fn all_of_it(_: &Raster) -> Option<Matte> {
            Matte::from_values(1, 1, vec![1.0])
        }
        let means = Means {
            system: all_of_it,
            ..testing::means(Some(folder("system")), right)
        };
        assert_eq!(means.find(&picture()).unwrap().share(), 1.0);
        assert!(!means.folder.unwrap().exists());
    }

    /// The real model, downloaded once and named by the environment:
    /// `BROIDY_SUBJECT_MODEL=/where/BiRefNet-general-bb_swin_v1_tiny-epoch_232.onnx`.
    #[test]
    #[ignore = "runs BiRefNet itself (224 MB, some seconds and gigabytes): its file named by BROIDY_SUBJECT_MODEL"]
    fn the_model_finds_the_subject_of_a_picture_on_a_busy_ground() {
        let file = PathBuf::from(std::env::var_os("BROIDY_SUBJECT_MODEL").expect("the model's file"));
        let means = Means {
            folder: file.parent().map(Path::to_path_buf),
            system: none,
            ..Means::of(&Settings::default())
        };
        assert_eq!(means.file(), Some(file));
        // A red disc on a checked ground of greys.
        let picture = Raster::from_fn(600, 400, |x, y| {
            if (f64::from(x) - 300.0).hypot(f64::from(y) - 200.0) < 120.0 {
                [210, 40, 35, 255]
            } else if (x / 25 + y / 25) % 2 == 0 {
                [80, 80, 90, 255]
            } else {
                [170, 170, 160, 255]
            }
        });
        let started = std::time::Instant::now();
        let matte = means.find(&picture).unwrap().cleaned();
        eprintln!("found in {:?}", started.elapsed());
        // The disc is 0.19 of the picture.
        assert!((0.16..0.22).contains(&matte.share()), "{}", matte.share());
        assert_eq!(
            (matte.at(0.5, 0.5), matte.at(0.05, 0.05), matte.at(0.95, 0.9)),
            (1.0, 0.0, 0.0)
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "asks the Mac's own Vision, from macOS 14 on, which a machine with no graphics may not have"]
    fn the_macs_vision_finds_the_subject_of_a_picture_on_a_busy_ground() {
        let picture = Raster::from_fn(600, 400, |x, y| {
            if (f64::from(x) - 300.0).hypot(f64::from(y) - 200.0) < 120.0 {
                [210, 40, 35, 255]
            } else if (x / 25 + y / 25) % 2 == 0 {
                [80, 80, 90, 255]
            } else {
                [170, 170, 160, 255]
            }
        });
        let started = std::time::Instant::now();
        let matte = system(&picture).expect("Vision looked").cleaned();
        eprintln!("found in {:?}, {:?}", started.elapsed(), matte.size());
        assert!((0.16..0.22).contains(&matte.share()), "{}", matte.share());
        assert_eq!((matte.at(0.5, 0.5), matte.at(0.05, 0.05)), (1.0, 0.0));
    }
}
