//! A video written as an MP4: on a Mac by the system's own writer
//! (AVFoundation's, H.264), which is there with the system; elsewhere
//! by a program named ffmpeg, where one is found on the PATH. Nothing
//! is brought with the app for it, downloaded or installed.

use std::ffi::OsStr;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};

/// How many frames a second ffmpeg is handed, steadily.
pub const RATE: f64 = 30.0;

/// What ffmpeg goes by, as a file.
const FFMPEG: &str = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };

/// The program named ffmpeg among the folders a PATH lists, the first
/// there is: a file, and on Mac and Linux one that may be run.
pub fn ffmpeg_on(path: &OsStr) -> Option<PathBuf> {
    std::env::split_paths(path)
        .filter(|folder| folder.is_absolute())
        .map(|folder| folder.join(FFMPEG))
        .find(|file| runs(file))
}

#[cfg(unix)]
fn runs(file: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt as _;
    std::fs::metadata(file).is_ok_and(|found| found.is_file() && found.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn runs(file: &Path) -> bool {
    file.is_file()
}

/// What ffmpeg is told: frames of red, green, blue and alpha come in
/// at a steady thirty a second, and go out as H.264, quickly made, of
/// an even quality (20), in the colors every player reads (4:2:0), with
/// the file's index at its front.
pub fn ffmpeg_told(size: (u32, u32), to: &Path) -> Vec<std::ffi::OsString> {
    let mut told: Vec<std::ffi::OsString> = [
        "-y",
        "-loglevel",
        "error",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-s",
        &format!("{}x{}", size.0, size.1),
        "-r",
        "30",
        "-i",
        "-",
        "-an",
        "-c:v",
        "libx264",
        "-preset",
        "fast",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-movflags",
        "+faststart",
        "-f",
        "mp4",
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    told.push(to.into());
    told
}

/// An MP4 being written by ffmpeg, its frames piped in.
pub struct Piped {
    program: Child,
    into: Option<ChildStdin>,
    said: Option<std::thread::JoinHandle<String>>,
    /// How many frames it has been handed, and the last of them.
    handed: u64,
    last: Vec<u8>,
}

impl Piped {
    pub fn new(ffmpeg: &Path, size: (u32, u32), to: &Path) -> Result<Piped, String> {
        let mut command = Command::new(ffmpeg);
        command
            .args(ffmpeg_told(size, to))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // (With no window of its own flashing up.)
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt as _;
            command.creation_flags(0x0800_0000);
        }
        let mut program = command
            .spawn()
            .map_err(|why| format!("ffmpeg couldn't be started: {why}"))?;
        let into = program.stdin.take();
        // (What it says of what goes wrong is read as it says it, so
        // that it never waits to be heard.)
        let said = program.stderr.take().map(|mut said| {
            std::thread::spawn(move || {
                let mut all = String::new();
                let _ = std::io::Read::read_to_string(&mut said, &mut all);
                all
            })
        });
        Ok(Piped {
            program,
            into,
            said,
            handed: 0,
            last: Vec::new(),
        })
    }

    fn hand(&mut self, rgba: &[u8]) -> Result<(), String> {
        let Some(into) = &mut self.into else {
            return Err("ffmpeg takes no more frames.".into());
        };
        into.write_all(rgba)
            .map_err(|why| format!("ffmpeg stopped taking frames: {why}"))?;
        self.handed += 1;
        Ok(())
    }

    /// A frame, and when it's shown. (Thirty a second, steadily: where
    /// one comes later than its turn, the one before it is handed again
    /// meanwhile.)
    pub fn frame(&mut self, rgba: &[u8], at: f64) -> Result<(), String> {
        let turn = (at * RATE).round() as u64;
        while self.handed < turn && !self.last.is_empty() {
            let again = std::mem::take(&mut self.last);
            let handed = self.hand(&again);
            self.last = again;
            handed?;
        }
        self.hand(rgba)?;
        self.last.clear();
        self.last.extend_from_slice(rgba);
        Ok(())
    }

    /// The last frame stays up until `end`, and the file is whole.
    pub fn finish(mut self, end: f64) -> Result<(), String> {
        let turns = (end * RATE).round() as u64;
        while self.handed < turns && !self.last.is_empty() {
            let again = std::mem::take(&mut self.last);
            let handed = self.hand(&again);
            self.last = again;
            handed?;
        }
        drop(self.into.take());
        let ended = self.program.wait().map_err(|why| format!("ffmpeg was lost: {why}"))?;
        let said = self.said.take().and_then(|said| said.join().ok()).unwrap_or_default();
        if ended.success() {
            return Ok(());
        }
        let said = said
            .trim()
            .lines()
            .last()
            .unwrap_or("it says nothing of why")
            .to_string();
        Err(format!("ffmpeg couldn't write the video: {said}"))
    }
}

impl Drop for Piped {
    /// Given up, it's ended.
    fn drop(&mut self) {
        if self.into.take().is_some() {
            let _ = self.program.kill();
            let _ = self.program.wait();
        }
    }
}

/// The Mac's own writer.
#[cfg(target_os = "macos")]
pub mod mac {
    use objc2::encode::{Encode, Encoding};
    use objc2::msg_send;
    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, Bool};
    use objc2_core_video::{
        CVPixelBuffer, CVPixelBufferCreate, CVPixelBufferGetBaseAddress, CVPixelBufferGetBytesPerRow,
        CVPixelBufferLockBaseAddress, CVPixelBufferLockFlags, CVPixelBufferUnlockBaseAddress,
        kCVPixelFormatType_32BGRA, kCVReturnSuccess,
    };
    use objc2_foundation::{NSError, NSString, NSURL};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::{Duration, Instant};

    // AVFoundation, the Mac's own reading and writing of video, and the
    // time it's told in: there with the system.
    #[link(name = "AVFoundation", kind = "framework")]
    unsafe extern "C" {
        static AVFileTypeMPEG4: &'static NSString;
        static AVMediaTypeVideo: &'static NSString;
        static AVVideoCodecKey: &'static NSString;
        static AVVideoCodecTypeH264: &'static NSString;
        static AVVideoWidthKey: &'static NSString;
        static AVVideoHeightKey: &'static NSString;
        static AVVideoCompressionPropertiesKey: &'static NSString;
        static AVVideoAverageBitRateKey: &'static NSString;
        static AVVideoMaxKeyFrameIntervalKey: &'static NSString;
    }

    #[link(name = "CoreMedia", kind = "framework")]
    unsafe extern "C" {}

    /// A moment of a video, as CoreMedia has one: so many of a second's
    /// parts.
    #[repr(C, packed(4))]
    #[derive(Clone, Copy)]
    struct CMTime {
        value: i64,
        timescale: i32,
        flags: u32,
        epoch: i64,
    }

    // SAFETY: CMTime is a C struct of these four, in this order, packed
    // to four bytes, and nameless but for its typedef.
    unsafe impl Encode for CMTime {
        const ENCODING: Encoding = Encoding::Struct("?", &[i64::ENCODING, i32::ENCODING, u32::ENCODING, i64::ENCODING]);
    }

    /// A second's parts a moment is told in.
    const PARTS: i32 = 600;

    fn moment(seconds: f64) -> CMTime {
        CMTime {
            value: (seconds * f64::from(PARTS)).round() as i64,
            timescale: PARTS,
            // (kCMTimeFlags_Valid.)
            flags: 1,
            epoch: 0,
        }
    }

    /// How long the writer is waited for, to take a frame or to finish.
    const PATIENCE: Duration = Duration::from_secs(30);

    /// An MP4 being written by the Mac.
    pub struct Written {
        writer: Retained<AnyObject>,
        input: Retained<AnyObject>,
        adaptor: Retained<AnyObject>,
        size: (u32, u32),
        /// The moment of the last frame it took.
        last: Option<i64>,
        /// It was finished.
        over: bool,
    }

    fn number(of: i64) -> Result<Retained<AnyObject>, String> {
        let class = AnyClass::get(c"NSNumber").ok_or("The Mac's numbers weren't found.")?;
        // SAFETY: numberWithLongLong: takes a long long and gives an NSNumber.
        Ok(unsafe { msg_send![class, numberWithLongLong: of] })
    }

    fn table() -> Result<Retained<AnyObject>, String> {
        let class = AnyClass::get(c"NSMutableDictionary").ok_or("The Mac's tables weren't found.")?;
        // SAFETY: dictionary gives a new, empty NSMutableDictionary.
        Ok(unsafe { msg_send![class, dictionary] })
    }

    fn put(table: &AnyObject, key: &NSString, value: &AnyObject) {
        // SAFETY: setObject:forKey: takes an object and a key that can
        // be copied, which an NSString can.
        let _: () = unsafe { msg_send![table, setObject: value, forKey: key] };
    }

    fn why(writer: &AnyObject) -> String {
        // SAFETY: error gives the writer's NSError, or nil.
        let error: Option<Retained<NSError>> = unsafe { msg_send![writer, error] };
        error.map_or_else(
            || "the Mac says nothing of why".to_string(),
            |error| error.localizedDescription().to_string(),
        )
    }

    impl Written {
        /// Begins an MP4 of frames so wide and so tall (both even), in
        /// a file that isn't there yet.
        pub fn new(size: (u32, u32), to: &Path) -> Result<Written, String> {
            let lost = "The Mac's video writer wasn't found.";
            let (writers, inputs, adaptors) = (
                AnyClass::get(c"AVAssetWriter").ok_or(lost)?,
                AnyClass::get(c"AVAssetWriterInput").ok_or(lost)?,
                AnyClass::get(c"AVAssetWriterInputPixelBufferAdaptor").ok_or(lost)?,
            );
            let url = NSURL::fileURLWithPath(&NSString::from_str(&to.to_string_lossy()));
            // SAFETY: the constants are AVFoundation's own NSStrings,
            // there for as long as the framework is; and each message is
            // sent as AVFoundation declares it: a writer for a file's URL
            // and a kind of file (or nil, and an error); an input for a
            // kind of media and a table of settings; an adaptor for an
            // input and a table of what its pixel buffers are.
            unsafe {
                let writer: Result<Retained<AnyObject>, Retained<NSError>> =
                    msg_send![writers, assetWriterWithURL: &*url, fileType: AVFileTypeMPEG4, error: _];
                let writer = writer.map_err(|error| error.localizedDescription().to_string())?;
                let (wide, tall) = (i64::from(size.0), i64::from(size.1));
                // (Four bits a dot a second, between 2 and 20 Mbit/s; a
                // whole picture at least every 90 frames.)
                let rate = (wide * tall * 4).clamp(2_000_000, 20_000_000);
                let squeezed = table()?;
                put(&squeezed, AVVideoAverageBitRateKey, &*number(rate)?);
                put(&squeezed, AVVideoMaxKeyFrameIntervalKey, &*number(90)?);
                let settings = table()?;
                put(&settings, AVVideoCodecKey, AVVideoCodecTypeH264);
                put(&settings, AVVideoWidthKey, &*number(wide)?);
                put(&settings, AVVideoHeightKey, &*number(tall)?);
                put(&settings, AVVideoCompressionPropertiesKey, &squeezed);
                let input: Retained<AnyObject> = msg_send![
                    inputs,
                    assetWriterInputWithMediaType: AVMediaTypeVideo,
                    outputSettings: &*settings
                ];
                let _: () = msg_send![&*input, setExpectsMediaDataInRealTime: false];
                let none: Option<&AnyObject> = None;
                let adaptor: Retained<AnyObject> = msg_send![
                    adaptors,
                    assetWriterInputPixelBufferAdaptorWithAssetWriterInput: &*input,
                    sourcePixelBufferAttributes: none
                ];
                let fits: Bool = msg_send![&*writer, canAddInput: &*input];
                if !fits.as_bool() {
                    return Err("The Mac's video writer doesn't take a picture of this size.".into());
                }
                let _: () = msg_send![&*writer, addInput: &*input];
                let begun: Bool = msg_send![&*writer, startWriting];
                if !begun.as_bool() {
                    return Err(why(&writer));
                }
                let _: () = msg_send![&*writer, startSessionAtSourceTime: moment(0.0)];
                Ok(Written {
                    writer,
                    input,
                    adaptor,
                    size,
                    last: None,
                    over: false,
                })
            }
        }

        /// A frame, and when it's shown: timed as it was taken.
        pub fn frame(&mut self, rgba: &[u8], at: f64) -> Result<(), String> {
            let (wide, tall) = (self.size.0 as usize, self.size.1 as usize);
            if rgba.len() != wide * tall * 4 {
                return Err("A frame of another size than the video's.".into());
            }
            let mut at = moment(at);
            // (No two at one moment, and none before the one before.)
            if let Some(last) = self.last
                && at.value <= last
            {
                at.value = last + 1;
            }
            self.last = Some(at.value);
            // SAFETY: a pixel buffer of the video's size is made, held
            // still while it's written into row by row within what it
            // says a row and the whole of it hold, and handed to the
            // adaptor, which keeps it as long as it needs it.
            unsafe {
                let since = Instant::now();
                loop {
                    let ready: Bool = msg_send![&*self.input, isReadyForMoreMediaData];
                    if ready.as_bool() {
                        break;
                    }
                    let status: isize = msg_send![&*self.writer, status];
                    if status != 1 {
                        return Err(why(&self.writer));
                    }
                    if since.elapsed() > PATIENCE {
                        return Err("The Mac's video writer stopped taking frames.".into());
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                let mut made: *mut CVPixelBuffer = std::ptr::null_mut();
                let so = CVPixelBufferCreate(
                    None,
                    wide,
                    tall,
                    kCVPixelFormatType_32BGRA,
                    None,
                    std::ptr::NonNull::from(&mut made),
                );
                let buffer = (std::ptr::NonNull::new(made))
                    .filter(|_| so == kCVReturnSuccess)
                    .map(|made| objc2_core_foundation::CFRetained::from_raw(made))
                    .ok_or("The Mac had no room for a frame.")?;
                if CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) != kCVReturnSuccess {
                    return Err("A frame couldn't be written into.".into());
                }
                let base = CVPixelBufferGetBaseAddress(&buffer).cast::<u8>();
                let row = CVPixelBufferGetBytesPerRow(&buffer);
                if base.is_null() || row < wide * 4 {
                    CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty());
                    return Err("A frame couldn't be written into.".into());
                }
                for y in 0..tall {
                    let line = std::slice::from_raw_parts_mut(base.add(y * row), wide * 4);
                    for (to, from) in
                        (line.as_chunks_mut::<4>().0.iter_mut()).zip(rgba[y * wide * 4..].as_chunks::<4>().0)
                    {
                        // (Blue, green, red, alpha, as the Mac has them.)
                        (to[0], to[1], to[2], to[3]) = (from[2], from[1], from[0], 255);
                    }
                }
                CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty());
                let taken: Bool = msg_send![
                    &*self.adaptor,
                    appendPixelBuffer: &*buffer,
                    withPresentationTime: at
                ];
                if !taken.as_bool() {
                    return Err(why(&self.writer));
                }
            }
            Ok(())
        }

        /// The last frame stays up until `end`, and the file is whole.
        pub fn finish(mut self, end: f64) -> Result<(), String> {
            self.over = true;
            let mut end = moment(end);
            if let Some(last) = self.last
                && end.value <= last
            {
                end.value = last + 1;
            }
            let done = Arc::new(AtomicBool::new(false));
            let told = done.clone();
            let over = block2::RcBlock::new(move || told.store(true, Ordering::SeqCst));
            // SAFETY: the input is told no more comes, the writer where
            // the video ends, and to finish, saying so through a block
            // that takes and gives nothing.
            unsafe {
                let _: () = msg_send![&*self.input, markAsFinished];
                let _: () = msg_send![&*self.writer, endSessionAtSourceTime: end];
                let _: () = msg_send![&*self.writer, finishWritingWithCompletionHandler: &*over];
            }
            let since = Instant::now();
            while !done.load(Ordering::SeqCst) {
                if since.elapsed() > PATIENCE {
                    return Err("The Mac's video writer didn't finish.".into());
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            // SAFETY: status gives an AVAssetWriterStatus, an NSInteger.
            let status: isize = unsafe { msg_send![&*self.writer, status] };
            // (AVAssetWriterStatusCompleted.)
            match status {
                2 => Ok(()),
                _ => Err(why(&self.writer)),
            }
        }
    }

    impl Drop for Written {
        /// Given up before it was finished: nothing more is written.
        fn drop(&mut self) {
            if !self.over {
                // SAFETY: cancelWriting takes and gives nothing.
                let _: () = unsafe { msg_send![&*self.writer, cancelWriting] };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("broidy-video-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// A file that may be run, with nothing in it: never run here.
    fn program(file: &Path) {
        std::fs::write(file, b"").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn ffmpeg_is_a_program_of_that_name_on_the_path_and_nothing_else() {
        let root = folder("path");
        let (empty, other, has, later) = (
            root.join("empty"),
            root.join("other"),
            root.join("has"),
            root.join("later"),
        );
        for folder in [&empty, &other, &has, &later] {
            std::fs::create_dir_all(folder).unwrap();
        }
        program(&other.join("ffmpeg-like"));
        // (A folder of that name isn't the program; nor, on Mac and
        // Linux, a file that can't be run.)
        std::fs::create_dir_all(empty.join(FFMPEG)).unwrap();
        #[cfg(unix)]
        std::fs::write(other.join(FFMPEG), b"").unwrap();
        program(&has.join(FFMPEG));
        program(&later.join(FFMPEG));
        let path = |folders: &[&PathBuf]| std::env::join_paths(folders.iter().copied()).unwrap();
        assert_eq!(ffmpeg_on(&path(&[&empty, &other])), None);
        assert_eq!(
            ffmpeg_on(&path(&[&empty, &other, &has, &later])),
            Some(has.join(FFMPEG))
        );
        assert_eq!(ffmpeg_on(&path(&[&later, &has])), Some(later.join(FFMPEG)));
        assert_eq!(ffmpeg_on(OsStr::new("")), None);
        // (And never from the folder the app happens to run in.)
        assert_eq!(ffmpeg_on(OsStr::new("has")), None);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ffmpeg_is_told_thirty_frames_a_second_in_and_h264_out() {
        let told = ffmpeg_told((1180, 760), Path::new("/somewhere/a lesson.mp4"));
        let told: Vec<String> = told.iter().map(|word| word.to_string_lossy().to_string()).collect();
        let after = |word: &str| {
            let at = told
                .iter()
                .position(|told| told == word)
                .unwrap_or_else(|| panic!("{word}"));
            told[at + 1].as_str()
        };
        // Raw frames, from its input, steadily.
        assert_eq!(
            (after("-f"), after("-pix_fmt"), after("-s")),
            ("rawvideo", "rgba", "1180x760")
        );
        assert_eq!((after("-r"), after("-i")), ("30", "-"));
        assert!(told.iter().position(|word| word == "-r") < told.iter().position(|word| word == "-i"));
        // H.264, quick, of an even quality, 4:2:0, the index at the front, no sound.
        assert_eq!(
            (after("-c:v"), after("-preset"), after("-crf")),
            ("libx264", "fast", "20")
        );
        assert_eq!(after("-movflags"), "+faststart");
        assert!(told.contains(&"yuv420p".to_string()) && told.contains(&"-an".to_string()));
        assert_eq!(told.last().unwrap(), "/somewhere/a lesson.mp4");
    }

    /// The Mac's own writer makes a file a player reads: an MP4, by its
    /// first box, with its index and its pictures in it, H.264.
    #[cfg(target_os = "macos")]
    #[test]
    fn the_mac_writes_an_mp4_of_the_frames_its_given() {
        let folder = folder("mac");
        let file = folder.join("trial.mp4");
        let size = (320u32, 200u32);
        let mut video = mac::Written::new(size, &file).expect("the Mac's writer is there");
        for k in 0..30u32 {
            let mut rgba = vec![255u8; (size.0 * size.1 * 4) as usize];
            // (A band that moves down the picture.)
            for dot in rgba
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .skip((k * 6 * size.0) as usize)
                .take((size.0 * 8) as usize)
            {
                (dot[0], dot[1], dot[2]) = (40, 140, 255);
            }
            video.frame(&rgba, f64::from(k) / 30.0).expect("a frame is taken");
        }
        video.finish(1.0).expect("the video is finished");
        let bytes = std::fs::read(&file).unwrap();
        let has = |name: &[u8]| bytes.windows(name.len()).any(|there| there == name);
        assert_eq!(&bytes[4..8], b"ftyp");
        assert!(has(b"moov") && has(b"mdat") && has(b"avc1"), "{} bytes", bytes.len());
        assert!(bytes.len() > 1500, "{} bytes", bytes.len());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
