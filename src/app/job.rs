//! Travaux de fond (export en PDF, mise en ligne) : chacun a son fil, pour
//! que la fenêtre ne se fige pas ; son résultat s'attend image après image.

use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use eframe::egui;

/// Résultat d'un travail, ou ce qui l'a empêché.
type Outcome<T> = Result<T, String>;

/// Lance `work` dans son fil ; son résultat arrivera par là.
pub fn start<T: Send + 'static>(
    work: impl FnOnce() -> Outcome<T> + Send + 'static,
) -> Receiver<Outcome<T>> {
    let (send, result) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = send.send(work());
    });
    result
}

/// À chaque image : le résultat s'il est arrivé, `None` si le travail
/// continue (une autre image est demandée). `stopped` : l'erreur si le fil
/// s'est arrêté sans rien donner.
pub fn poll<T>(
    result: &Receiver<Outcome<T>>,
    ctx: &egui::Context,
    stopped: &str,
) -> Option<Outcome<T>> {
    match result.try_recv() {
        Ok(result) => Some(result),
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(Duration::from_millis(100));
            None
        }
        Err(TryRecvError::Disconnected) => Some(Err(stopped.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_is_awaited_and_a_stopped_one_is_an_error() {
        let ctx = egui::Context::default();
        let (send, result) = mpsc::channel::<Outcome<i32>>();
        assert_eq!(poll(&result, &ctx, "arrêté"), None);
        send.send(Ok(1)).unwrap();
        assert_eq!(poll(&result, &ctx, "arrêté"), Some(Ok(1)));
        drop(send);
        assert_eq!(
            poll(&result, &ctx, "arrêté"),
            Some(Err("arrêté".to_owned()))
        );
        assert_eq!(start(|| Ok(2)).recv(), Ok(Ok(2)));
    }
}
