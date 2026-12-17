//! Co-Autor: OpenAI Codex
//! AP-10. Eine gemeinsame Instanz je Prozess, außerhalb der Tokio-Laufzeit bauen.
//! Keine DB-Clients in den Webpfad zurückgeben. Externe Dienste separat begrenzen.
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::sync::oneshot;
use tokio::time::{Instant, timeout_at};

type Auftrag = Box<dyn FnOnce() + Send>;

#[derive(Debug, Clone)]
pub struct Kern(mpsc::SyncSender<Auftrag>);

#[derive(Debug, PartialEq, Eq)]
pub enum Fehler {
    /// Kein Start, HTTP 503.
    Belegt,
    /// Status anhand der Vorgangs-ID prüfen. Niemals blind erneut buchen.
    AusgangOffen,
}

impl Kern {
    pub fn neu() -> std::io::Result<Self> {
        // Auch bei kaltem Start den gesamten Teststoß aufnehmen.
        Self::start(8, 20)
    }
    fn start(anzahl: usize, plaetze: usize) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::sync_channel::<Auftrag>(plaetze);
        let rx = Arc::new(Mutex::new(rx));
        for i in 0..anzahl {
            let empfang = rx.clone();
            std::thread::Builder::new()
                .name(format!("kern-{i}"))
                .spawn(move || {
                    loop {
                        let Ok(lock) = empfang.lock() else { break };
                        let job = lock.recv();
                        drop(lock);
                        let Ok(job) = job else { break };
                        // Panik verwirft den Antwortkanal, der Pool behält seine Kapazität.
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                })?;
        }
        Ok(Self(tx))
    }

    pub async fn aufruf<T: Send + 'static>(
        &self,
        arbeit: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Fehler> {
        self.mit_frist(Duration::from_secs(2), Duration::from_secs(30), arbeit)
            .await
    }

    async fn mit_frist<T: Send + 'static>(
        &self,
        warten: Duration,
        gesamt: Duration,
        arbeit: impl FnOnce() -> T + Send + 'static,
    ) -> Result<T, Fehler> {
        let jetzt = Instant::now();
        let start = jetzt + warten.min(gesamt);
        let (bereit, mut beginn) = oneshot::channel();
        let (tx, rx) = oneshot::channel();
        self.0
            .try_send(Box::new(move || {
                if Instant::now() < start && !tx.is_closed() && bereit.send(()).is_ok() {
                    let _ = tx.send(arbeit());
                }
            }))
            .map_err(|_| Fehler::Belegt)?;
        match timeout_at(start, &mut beginn).await {
            Ok(Ok(())) => (),
            Ok(Err(_)) => return Err(Fehler::Belegt),
            Err(_) => {
                // Beim Rennen mit dem Timer kann der Start bereits bestätigt sein.
                beginn.close();
                beginn.try_recv().map_err(|_| Fehler::Belegt)?;
            }
        }
        timeout_at(jetzt + gesamt, rx)
            .await
            .map_err(|_| Fehler::AusgangOffen)?
            .map_err(|_| Fehler::AusgangOffen)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    // TECH-01 · Belegung, Fristablauf und Wiederaufnahme
    fn ueberlast_frist_und_erholung() {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("runtime")
            .block_on(async {
                let kern = Kern::start(1, 1).expect("pool");
                let (frei, block) = mpsc::channel();
                let (signal, start) = oneshot::channel();
                let k = kern.clone();
                let job = tokio::spawn(async move {
                    k.mit_frist(
                        Duration::from_secs(1),
                        Duration::from_millis(250),
                        move || {
                            signal.send(()).expect("Start");
                            block
                                .recv_timeout(Duration::from_secs(5))
                                .expect("Freigabe");
                        },
                    )
                    .await
                });
                start.await.expect("läuft");
                let (falsch, pruefen) = mpsc::channel();
                assert_eq!(
                    kern.mit_frist(
                        Duration::from_millis(10),
                        Duration::from_secs(1),
                        move || falsch.send(())
                    )
                    .await,
                    Err(Fehler::Belegt)
                );
                assert_eq!(kern.aufruf(|| 1).await, Err(Fehler::Belegt));
                assert_eq!(job.await.expect("join"), Err(Fehler::AusgangOffen));
                frei.send(()).expect("frei");
                assert!(matches!(
                    pruefen.recv_timeout(Duration::from_secs(2)),
                    Err(mpsc::RecvTimeoutError::Disconnected)
                ));
                assert_eq!(kern.aufruf(|| 42).await, Ok(42));
            });
    }
}
