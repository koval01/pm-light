//! Linux: the desktop's portal asks for the printer and the paper first, so the document is laid out for the paper
//! chosen. The file is handed over in memory and never written to a disk.

use super::Job;
use ashpd::{
    Error,
    desktop::{
        ResponseError,
        print::{Orientation, PageSetup, PreparePrintOptions, PrintOptions, PrintProxy, Settings},
    },
};
use pm_light_core::print::paper::Paper;
use rustix::fs::{MemfdFlags, memfd_create};
use std::{
    fs::File,
    io::{Seek as _, Write as _},
};

/// Not the subject: a queue is read by others.
const TITLE: &str = "PM Light";
const POINTS_TO_A_MM: f64 = 72.0 / 25.4;
const A4_MM: (f64, f64) = (210.0, 297.0);

pub fn print(job: Job) {
    tokio::spawn(async move {
        match ask().await {
            Ok((paper, token)) => job.lay_out(paper, move |job, file| {
                job.finish(file, move |_, job, file| if hand_over(file, token) { Ok(()) } else { Err(job) });
            }),
            Err(Error::Response(ResponseError::Cancelled)) => log::info!("printing was cancelled"),
            Err(_) => {
                log::info!("no portal to print with");
                job.finish(None, |_, job, _| Err(job));
            }
        }
    });
}

async fn ask() -> Result<(Paper, u32), Error> {
    let portal = PrintProxy::new().await?;
    let options = PreparePrintOptions::default().set_modal(true);
    let request = portal.prepare_print(None, TITLE, Settings::default(), PageSetup::default(), options).await?;
    let chosen = request.response()?;
    Ok((paper(&chosen.page_setup), chosen.token))
}

/// The paper as it is printed on. The portal gives its sides as it lies in the tray, and apart whether it is turned.
fn paper(setup: &PageSetup) -> Paper {
    let (width, height) = setup.width.zip(setup.height).unwrap_or(A4_MM);
    let (width, height) = (width * POINTS_TO_A_MM, height * POINTS_TO_A_MM);
    match setup.orientation {
        Some(Orientation::Landscape | Orientation::ReverseLandscape) => Paper { width: height, height: width },
        _ => Paper { width, height },
    }
}

/// True once the file is on its way: what becomes of it there is told by a toast.
fn hand_over(file: &[u8], token: u32) -> bool {
    let Ok(file) = in_memory(file) else { return false };
    tokio::spawn(async move {
        let sent = async {
            let options = PrintOptions::default().set_token(token).set_modal(true);
            let request = PrintProxy::new().await?.print(None, TITLE, &file, options).await?;
            request.response()
        };
        if sent.await.is_err() {
            log::warn!("the portal did not take the printout");
            crate::actions::toast(crate::toasts::FAILED);
        }
    });
    true
}

fn in_memory(bytes: &[u8]) -> std::io::Result<File> {
    let mut file = File::from(memfd_create("printout", MemfdFlags::CLOEXEC)?);
    file.write_all(bytes)?;
    file.rewind()?;
    Ok(file)
}

#[cfg(test)]
mod tests;
