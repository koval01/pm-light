//! The picture that stands for a sender, in the list and over an open mail.

use super::{CURRENT, READER_AVATAR, Row, pixels_for};
use crate::{
    App, MailRow,
    pictures::{Logo, logo_of, picture_pixels},
};
use futures::{StreamExt, stream};
use parking_lot::Mutex;
use pm_light_core::{
    Service,
    model::{Message, MessageMeta},
};
use slint::{Image, Model, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, Weak};
use std::{
    collections::HashMap,
    sync::{Arc, LazyLock},
};

/// Past this the list has logos for what anyone will see before scrolling on.
pub(super) const LOGOS_AT_ONCE: usize = 40;
const LOGO_SEARCH: usize = 64;
/// Senders repeat, so one picture serves all their rows. This is enough for several screens of them.
const PICTURES_KEPT: usize = 256;
const LOGOS_TOGETHER: usize = 6;
const ROW_AVATAR: f32 = 34.0;

/// A sender, as far as a picture goes.
#[derive(Clone)]
pub(super) struct Who {
    address: String,
    /// Proton's server lets a logo stand for this one. Anyone at proton.me would have Proton's otherwise.
    has_logo: bool,
}

impl Who {
    pub(super) fn wrote(meta: &MessageMeta) -> Self {
        Self { address: meta.from.email.clone(), has_logo: meta.sender_picture }
    }

    /// The sender of a mail opened from the row `id`.
    pub(super) fn wrote_opened(service: &Service, mail: &MessageMeta, id: &str) -> Self {
        Self { has_logo: service.may_have_logo(mail, id), ..Self::wrote(mail) }
    }
}

/// A row's place in the list, its id and its sender.
type Wanted = (usize, String, Who);

/// The pixels of a sender's logo for a row, kept by address: the same sender comes back often.
fn row_pixels(address: &str, logo: Logo) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let side = pixels_for(ROW_AVATAR);
    let key = format!("{side}/{address}");
    let known = ROW_PIXELS.lock().get(&key).cloned();
    if known.is_some() {
        return known;
    }
    // Made with the lock free: other rows' logos are made at the same time.
    let made = picture_pixels(logo, side)?;
    let mut kept = ROW_PIXELS.lock();
    if kept.len() >= PICTURES_KEPT {
        kept.clear();
    }
    kept.insert(key, made.clone());
    drop(kept);
    Some(made)
}

static ROW_PIXELS: LazyLock<Mutex<HashMap<String, SharedPixelBuffer<Rgba8Pixel>>>> = LazyLock::new(Mutex::default);

/// Where a row should be: searching a long list for each logo would stall the window's thread.
fn row_near(rows: &ModelRc<MailRow>, id: &SharedString, index: usize) -> Option<(usize, MailRow)> {
    let first = index.saturating_sub(LOGO_SEARCH);
    let last = (index + LOGO_SEARCH).min(rows.row_count());
    (first..last).find_map(|at| rows.row_data(at).filter(|row| row.id == *id).map(|row| (at, row)))
}

/// A sender's picture: the logo Proton knows for the domain, or, when the person allowed it, their Gravatar.
pub(super) async fn picture_of(service: &Service, who: &Who) -> Option<String> {
    let logo = service.sender_logo(&who.address, who.has_logo, false).await;
    if logo.is_some() || !crate::preferences::get().gravatar {
        return logo;
    }
    service.sender_gravatar(&who.address).await
}

/// The pictures made so far, let go when where they come from changes.
pub fn forget_pictures() {
    ROW_PIXELS.lock().clear();
}

/// The first of `rows` with where they stand, for `ask`.
pub(super) fn wanted(rows: &[Row], base: usize) -> Vec<Wanted> {
    let first = rows.iter().take(LOGOS_AT_ONCE).enumerate();
    first.map(|(at, row)| (base + at, row.id.clone(), row.from.clone())).collect()
}

/// Looks for the pictures of rows that stand in the list already: an answer that comes before its row is lost, and the
/// row keeps its letters.
pub(super) fn ask(service: &Arc<Service>, app: &Weak<App>, wanted: Vec<Wanted>) {
    let (service, app) = (service.clone(), app.clone());
    tokio::spawn(stream::iter(wanted).for_each_concurrent(LOGOS_TOGETHER, move |(index, id, who)| {
        let (service, app) = (service.clone(), app.clone());
        async move {
            let logo = picture_of(&service, &who).await;
            let made = tokio::task::spawn_blocking(move || {
                logo.as_deref().and_then(logo_of).and_then(|logo| row_pixels(&who.address, logo))
            })
            .await;
            let pixels = made.ok().flatten();
            let id = SharedString::from(id);
            let _ = app.upgrade_in_event_loop(move |app| {
                let rows = app.get_rows();
                if let Some((at, mut row)) = row_near(&rows, &id, index) {
                    if let Some(pixels) = pixels {
                        row.logo = Image::from_rgba8(pixels);
                        row.has_logo = true;
                    }
                    row.logo_pending = false;
                    rows.set_row_data(at, row);
                }
            });
        }
    }));
}

/// For an open mail whose picture was not there in time.
pub(super) async fn logo_after(service: &Arc<Service>, app: &Weak<App>, message: &Message, id: &str) {
    let logo = picture_of(service, &Who::wrote_opened(service, &message.meta, id)).await;
    let side = pixels_for(READER_AVATAR);
    let made = tokio::task::spawn_blocking(move || {
        logo.as_deref().and_then(logo_of).and_then(|logo| picture_pixels(logo, side))
    });
    let Some(pixels) = made.await.ok().flatten() else { return };
    let id = id.to_string();
    let _ = app.upgrade_in_event_loop(move |app| {
        if CURRENT.lock().as_deref() == Some(id.as_str()) {
            app.set_sender_has_logo(true);
            app.set_sender_logo(Image::from_rgba8(pixels));
        }
    });
}

#[cfg(test)]
mod tests;
