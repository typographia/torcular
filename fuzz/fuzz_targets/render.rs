#![no_main]

use libfuzzer_sys::fuzz_target;
use std::sync::mpsc;
use std::time::Duration;
use torcular_content::{document_info, FontSearch, Interpreter};
use torcular_render::{
    render, render_tile, with_cancel_handle, clear_image_cache, CancelHandle, Viewport,
};
use torcular_syntax::{Document, LoadOptions};

/// Full first-page path: object graph → content interpreter → display list →
/// raster.  Only the first page is exercised to keep throughput usable.
///
/// A watchdog cancels the raster after five seconds: a single display-list
/// operation (a huge image, a pathological path) used to run unbounded —
/// the 4473×4473 fuzz case took 34 s — and cancellation bounds that while
/// fast inputs still complete normally.
fuzz_target!(|data: &[u8]| {
    let options = LoadOptions {
        max_decompressed_size: Some(8 * 1024 * 1024),
        ..LoadOptions::default()
    };
    let Ok(document) = Document::load_mem_with_options(data, options) else {
        return;
    };
    let Ok(info) = document_info(&document) else {
        return;
    };
    let Some(page) = info.pages.first() else {
        return;
    };
    let search = FontSearch::bundled();
    let mut interpreter =
        Interpreter::for_page_with_search(&document, page.object_id, page.index, page.page_box.clone(), &search);
    if interpreter.run_page(&document, page.object_id).is_err() {
        return;
    }
    let _ = interpreter.run_annotations(&document, page.object_id, &search);
    let (_, display_list) = interpreter.finish_page();
    let viewport = Viewport::from_page_box(&page.page_box, 36.0);
    let handle = CancelHandle::new();
    let (sender, receiver) = mpsc::channel::<()>();
    let watchdog_handle = handle.clone();
    let watchdog = std::thread::spawn(move || {
        // Receiving the disarm signal (or the channel closing when the
        // render thread finishes) prevents a cancel; the timeout cancels.
        if receiver.recv_timeout(Duration::from_secs(5)).is_err() {
            watchdog_handle.cancel();
        }
    });
    let rendered = with_cancel_handle(handle, || {
        let _ = render(&display_list, &viewport);
        let _ = render_tile(&display_list, &viewport, 0, 0, 64, 64);
    });
    drop(sender);
    let _ = watchdog.join();
    let _ = rendered;
    // Harness hygiene: a real reader releases the decoded-image working
    // set when the document closes.  Without this the global image cache
    // retains pixmaps across fuzz iterations and RSS accumulates to the
    // cgroup limit (campaign findings 2026-11-11).
    clear_image_cache();
});
