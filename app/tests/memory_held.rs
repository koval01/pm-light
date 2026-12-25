//! A quick run through mails full of photographs, on the threads the app has, held to a limit of memory. A test of the
//! page alone passed while the app held 300 MB: the mail was small, and what its threads had freed stayed with the
//! program. So pictures are gathered here by several tasks, sealed on others, put into a page on a third, as in the app.
//! On macOS and Linux, by the count each system's footer shows.
#![cfg(all(any(target_os = "macos", target_os = "linux"), not(checked_memory)))]

use base64::{Engine as _, engine::general_purpose::STANDARD};
use image::{RgbImage, codecs::jpeg::JpegEncoder};
use pm_light_core::page::{Fonts, Page, STACK, Sight};
use std::{
    fmt::Write as _,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    time::Duration,
};

#[path = "../src/memory/freed.rs"]
mod freed;
#[cfg(target_os = "linux")]
#[path = "../src/memory/rollup.rs"]
mod rollup;

const MAILS: usize = 16;
const PHOTOS: u32 = 12;
/// What the mails may take at the most, and once they are left alone. The window, with the system's libraries, its fonts
/// and its frame, takes some 40 MB more, and the two together are to stay under 100.
const MOST: u64 = 60;
const LEFT: u64 = 25;

#[cfg(target_os = "macos")]
fn megabytes() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage_info_v0>::uninit();
    let own = i32::try_from(std::process::id()).ok()?;
    // Safety: the buffer has the size this flavor writes, and is read only if the call succeeded.
    unsafe {
        (libc::proc_pid_rusage(own, libc::RUSAGE_INFO_V0, usage.as_mut_ptr().cast()) == 0)
            .then(|| usage.assume_init().ri_phys_footprint / (1024 * 1024))
    }
}

#[cfg(target_os = "linux")]
fn megabytes() -> Option<u64> {
    Some(rollup::private_in(&std::fs::read_to_string("/proc/self/smaps_rollup").ok()?)?.held / (1024 * 1024))
}

/// A picture the size of a photograph, with grain enough to weigh as one.
fn photo(number: u32) -> Option<Vec<u8>> {
    let mut grain = number + 1;
    let picture = RgbImage::from_fn(1400, 930, |x, y| {
        grain = grain.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let light = (x / 8 + y / 8 + (grain >> 27)) % 256;
        image::Rgb([light, 255 - light, (light + number * 20) % 256].map(|value| u8::try_from(value).unwrap_or(0)))
    });
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, 70).encode_image(&picture).ok()?;
    Some(file)
}

/// One mail with its pictures in place, put together as the app does it.
async fn mail(photos: &[Arc<Vec<u8>>]) -> Option<String> {
    let gathered: Vec<_> = photos
        .iter()
        .cloned()
        .map(|photo| {
            tokio::spawn(async move {
                let mut file = Vec::new();
                for part in photo.chunks(16 * 1024) {
                    file.extend_from_slice(part);
                    tokio::task::yield_now().await;
                }
                let address = format!("data:image/jpeg;base64,{}", STANDARD.encode(&file));
                let kept = address.clone();
                drop(tokio::task::spawn_blocking(move || std::hint::black_box(serde_json::to_vec(&kept)).is_ok()));
                address
            })
        })
        .collect();
    let mut html = String::new();
    for picture in gathered {
        let _ = write!(html, "<p>A photo</p><img width=480 src=\"{}\">", picture.await.ok()?);
    }
    Some(html)
}

#[test]
fn a_run_through_mails_of_photographs_stays_within_its_limit() {
    let photos: Vec<Arc<Vec<u8>>> = (0..PHOTOS).filter_map(photo).map(Arc::new).collect();
    let weight = photos.iter().map(|photo| photo.len()).sum::<usize>() / (1024 * 1024);
    assert!(weight >= 2, "{weight} MB of pictures a mail are no test");
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .thread_keep_alive(Duration::from_millis(500))
        .on_thread_park(freed::worker_rests)
        .build()
        .expect("a runtime");
    let (send, mails) = mpsc::channel::<String>();
    let (shown, bands) = mpsc::channel();
    let page = std::thread::Builder::new().stack_size(STACK).spawn(move || {
        let fonts = Fonts::system();
        let mut open = None;
        for html in mails {
            drop(open.take());
            let sight = Sight { width: 533, height: 685, scale: 1.0 };
            let mut page = Page::open(&html, &fonts, sight).expect("within the limits");
            drop(html);
            let _ = shown.send(page.paint(0, 1370));
            open = Some(page);
        }
        fonts.rest();
        freed::give_back();
    });
    let (most, over) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicBool::new(false)));
    let watch = std::thread::spawn({
        let (most, over) = (most.clone(), over.clone());
        move || {
            while !over.load(Ordering::Relaxed) {
                most.fetch_max(megabytes().unwrap_or(u64::MAX), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(10));
            }
        }
    });
    let mut band = Vec::new();
    for _ in 0..MAILS {
        send.send(runtime.block_on(mail(&photos)).expect("a mail")).expect("the page's thread");
        band = bands.recv_timeout(Duration::from_secs(60)).expect("a painted mail");
    }
    assert!(band.iter().any(|value| *value != u8::MAX), "nothing was painted");
    drop(send);
    page.expect("a thread").join().expect("the page's thread");
    over.store(true, Ordering::Relaxed);
    watch.join().expect("the watch");
    std::thread::sleep(Duration::from_secs(1));
    let (most, left) = (most.load(Ordering::Relaxed), megabytes().expect("a figure"));
    println!("{weight} MB of pictures a mail: {most} MB at the most, {left} MB left");
    assert!(most <= MOST, "{most} MB at the most, over {MOST}");
    assert!(left <= LEFT, "{left} MB left, over {LEFT}");
}
