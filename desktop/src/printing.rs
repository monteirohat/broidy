//! A PDF printed with the system's own printing, with no file kept for
//! it.
//!
//! On a Mac it's the system's print panel, the one every program has:
//! the printer, how many copies, the paper, a picture of the page, the
//! page at its own size to begin with. On Windows it's handed to the
//! program that prints PDF files there, as Print in a PDF's own menu in
//! the File Explorer does. On Linux it's sent to the printer that's set
//! as the one to print on, by CUPS's `lp`, at its own size.

/// Prints `sheet`, a PDF, called `name` where the system says what's
/// being printed. Whether it was printed (not, where it was given up in
/// the print panel), or why it couldn't be.
#[cfg(target_os = "macos")]
pub fn print_pdf(sheet: &[u8], name: &str) -> Result<bool, String> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSPrintOperation;
    use objc2_foundation::NSString;

    let mtm = MainThreadMarker::new().ok_or("It's printed from the app's window.")?;
    let (view, info) = to_print(sheet, mtm)?;
    let printing = NSPrintOperation::printOperationWithView_printInfo(&view, &info);
    printing.setJobTitle(Some(&NSString::from_str(name)));
    printing.setShowsPrintPanel(true);
    printing.setShowsProgressPanel(true);
    Ok(printing.runOperation())
}

/// What's printed, the sheet's page on a view of its own, and how: on
/// paper of its size with no margins, as large as it is.
#[cfg(target_os = "macos")]
pub(crate) fn to_print(
    sheet: &[u8],
    mtm: objc2::MainThreadMarker,
) -> Result<
    (
        objc2::rc::Retained<objc2_app_kit::NSImageView>,
        objc2::rc::Retained<objc2_app_kit::NSPrintInfo>,
    ),
    String,
> {
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSImage, NSImageAlignment, NSImageFrameStyle, NSImageScaling, NSImageView, NSPaperOrientation, NSPrintInfo,
        NSPrintingPaginationMode,
    };
    use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};

    let unread = "The sheet couldn't be read to be printed.";
    let (wide, high) = page_size(sheet).ok_or(unread)?;
    let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(sheet)).ok_or(unread)?;
    // The page as large as it is, a point of the page a point of paper,
    // on paper of its size, turned as it is: it's printed at its own
    // size, as a template must be. (The Mac makes the picture of it a
    // little larger, A4 596 × 842, with nothing in what's more, at its
    // top and its right: it's put at the foot and the left, where the
    // page begins, and what's more is left off.)
    let size = NSSize::new(wide, high);
    let view = NSImageView::initWithFrame(mtm.alloc(), NSRect::new(NSPoint::new(0.0, 0.0), size));
    view.setImageFrameStyle(NSImageFrameStyle::None);
    view.setImageScaling(NSImageScaling::ScaleNone);
    view.setImageAlignment(NSImageAlignment::AlignBottomLeft);
    view.setImage(Some(&image));
    let info = NSPrintInfo::new();
    info.setOrientation(match wide > high {
        true => NSPaperOrientation::Landscape,
        false => NSPaperOrientation::Portrait,
    });
    info.setPaperSize(size);
    info.setTopMargin(0.0);
    info.setBottomMargin(0.0);
    info.setLeftMargin(0.0);
    info.setRightMargin(0.0);
    info.setHorizontallyCentered(false);
    info.setVerticallyCentered(false);
    info.setHorizontalPagination(NSPrintingPaginationMode::Clip);
    info.setVerticalPagination(NSPrintingPaginationMode::Clip);
    info.setScalingFactor(1.0);
    Ok((view, info))
}

/// The size of the sheet's page in points, as the PDF has it (none,
/// where the Mac can't read it).
#[cfg(target_os = "macos")]
pub fn page_size(sheet: &[u8]) -> Option<(f64, f64)> {
    use objc2_core_foundation::CFData;
    use objc2_core_graphics::{CGDataProvider, CGPDFBox, CGPDFDocument, CGPDFPage};
    let read = CGDataProvider::with_cf_data(Some(&CFData::from_bytes(sheet)))?;
    let document = CGPDFDocument::with_provider(Some(&read))?;
    let page = CGPDFDocument::page(Some(&document), 1)?;
    let size = CGPDFPage::box_rect(Some(&page), CGPDFBox::MediaBox).size;
    Some((size.width, size.height))
}

/// Prints `sheet`, a PDF, called `name` where the system says what's
/// being printed. Whether it was handed on to be printed, or why it
/// couldn't be.
#[cfg(windows)]
pub fn print_pdf(sheet: &[u8], name: &str) -> Result<bool, String> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{SE_ERR_NOASSOC, ShellExecuteW};
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    // (Kept until the program that prints it has read it: it's in the
    // system's temporary folder, and the next one of that name takes
    // its place.)
    let file = to_print(sheet, name)?;
    let wide = |words: &std::ffi::OsStr| words.encode_wide().chain([0]).collect::<Vec<u16>>();
    let (verb, file) = (wide("print".as_ref()), wide(file.as_os_str()));
    // SAFETY: both are wide strings ending in a nought, alive for the
    // call; the window, the arguments and the folder may be none.
    let done = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            file.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        )
    } as usize;
    match done {
        _ if done > 32 => Ok(true),
        _ if done == SE_ERR_NOASSOC as usize => Err(
            "There's no program on this computer that prints PDF files. Save the PDF, and print it from the \
             program that opens it."
                .into(),
        ),
        _ => Err(format!("Windows couldn't print it (error {done}).")),
    }
}

/// Prints `sheet`, a PDF, called `name` where the system says what's
/// being printed. Whether it was sent to be printed, or why it couldn't
/// be.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn print_pdf(sheet: &[u8], name: &str) -> Result<bool, String> {
    let file = to_print(sheet, name)?;
    // (At its own size: the printer doesn't make it fit the paper.)
    let sent = std::process::Command::new("lp")
        .args(["-t", name, "-o", "print-scaling=none", "--"])
        .arg(&file)
        .output();
    // (lp has handed it to CUPS by the time it's done.)
    let _ = std::fs::remove_file(&file);
    match sent {
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => Err(
            "There's no printing on this computer to send it to: CUPS's lp wasn't found. Save the PDF, and \
             print it from the program that opens it."
                .into(),
        ),
        Err(why) => Err(why.to_string()),
        Ok(done) if !done.status.success() => {
            let said = String::from_utf8_lossy(&done.stderr).trim().to_string();
            Err(if said.is_empty() {
                "lp couldn't print it.".into()
            } else {
                said
            })
        }
        Ok(_) => Ok(true),
    }
}

/// The sheet, written to a file of the name given in the system's
/// temporary folder, for it to be printed from.
#[cfg(not(target_os = "macos"))]
fn to_print(sheet: &[u8], name: &str) -> Result<std::path::PathBuf, String> {
    let folder = std::env::temp_dir().join("broidy-print");
    std::fs::create_dir_all(&folder).map_err(|why| why.to_string())?;
    // (A name with what a file's name can't have is made one that can.)
    let name: String = (name.chars())
        .map(|c| {
            if c.is_alphanumeric() || " -_".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    let file = folder.join(format!("{name}.pdf"));
    std::fs::write(&file, sheet).map_err(|why| why.to_string())?;
    Ok(file)
}
