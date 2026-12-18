//! One connected client's outbound queue, as seen from its room.
//!
//! The room never waits on a socket: every send is a `try_send` into a bounded queue. When a
//! slow client's queue is full:
//! - a **snapshot** is skipped (the next one carries the whole state again), but its events that
//!   must arrive (`CombatEvent::must_arrive`: loot, XP, quests, belt, travel...) are kept and
//!   ride the next snapshot that fits;
//! - a lost **Welcome or spawn/despawn** would leave the client's world wrong for good, so the
//!   link is marked for a resync: once the queue has room again the client gets a fresh
//!   `Welcome` (the full current state) instead of that tick's frames.
//!
//! A client whose queue stays full for `GIVE_UP_AFTER_SECS` is dropped: its socket closes
//! and the player can enter again.

use std::sync::Arc;

use rpg_core::protocol::{CombatEvent, ServerMessage, ServerSnapshot};
use tokio::sync::mpsc::{self, error::TrySendError};

/// How long a client may fall behind before the room lets it go.
pub const GIVE_UP_AFTER_SECS: f32 = 20.0;
/// Owed events kept for a lagging client (oldest dropped past this, with a warning).
const MAX_OWED_EVENTS: usize = 1024;

/// The client's socket task is gone: remove it from the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gone;

#[derive(Debug)]
pub struct ClientLink {
    tx: mpsc::Sender<Arc<ServerMessage>>,
    owed: Vec<CombatEvent>,
    resync: bool,
    behind_secs: f32,
}

impl ClientLink {
    pub fn new(tx: mpsc::Sender<Arc<ServerMessage>>) -> Self {
        Self {
            tx,
            owed: Vec::new(),
            resync: false,
            behind_secs: 0.0,
        }
    }

    /// The client missed a frame its world depends on and waits for a fresh `Welcome`.
    pub fn needs_welcome(&self) -> bool {
        self.resync
    }

    /// The queue has been full for too long: the client is not keeping up at all.
    pub fn gave_up(&self) -> bool {
        self.behind_secs >= GIVE_UP_AFTER_SECS
    }

    /// Hands the sender over (the room ends and says goodbye on its own task).
    pub fn into_sender(self) -> mpsc::Sender<Arc<ServerMessage>> {
        self.tx
    }

    /// Best effort (pongs, intent errors): fine to lose.
    pub fn send_lossy(&self, msg: Arc<ServerMessage>) -> Result<(), Gone> {
        match self.tx.try_send(msg) {
            Err(TrySendError::Closed(_)) => Err(Gone),
            _ => Ok(()),
        }
    }

    /// A frame the client's world depends on (`EntitySpawned`/`EntityDespawned`, `Welcome`).
    /// Skipped while a resync is pending (the coming `Welcome` covers it); a full queue
    /// schedules one.
    pub fn send_state(&mut self, msg: Arc<ServerMessage>) -> Result<(), Gone> {
        if self.resync {
            return Ok(());
        }
        match self.tx.try_send(msg) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => {
                self.resync = true;
                Ok(())
            }
            Err(TrySendError::Closed(_)) => Err(Gone),
        }
    }

    /// Sends the full-state `Welcome` a resync waits for; `welcome` is only built when the
    /// queue has room for it.
    pub fn send_welcome(
        &mut self,
        welcome: impl FnOnce() -> ServerMessage,
        dt_secs: f32,
    ) -> Result<(), Gone> {
        if self.tx.is_closed() {
            return Err(Gone);
        }
        if self.tx.capacity() == 0 {
            self.behind_secs += dt_secs;
            return Ok(());
        }
        match self.tx.try_send(Arc::new(welcome())) {
            Ok(()) => {
                self.resync = false;
                self.behind_secs = 0.0;
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                self.behind_secs += dt_secs;
                Ok(())
            }
            Err(TrySendError::Closed(_)) => Err(Gone),
        }
    }

    /// This tick's snapshot (`shared` wraps `snapshot`, so up-to-date clients share one
    /// allocation). While a resync is pending only its must-arrive events are kept.
    pub fn send_snapshot(
        &mut self,
        shared: &Arc<ServerMessage>,
        snapshot: &ServerSnapshot,
        dt_secs: f32,
    ) -> Result<(), Gone> {
        if self.resync {
            self.owe(&snapshot.events);
            return Ok(());
        }
        let msg = if self.owed.is_empty() {
            Arc::clone(shared)
        } else {
            let mut events = self.owed.clone();
            events.extend(snapshot.events.iter().cloned());
            Arc::new(ServerMessage::Snapshot(ServerSnapshot {
                events,
                ..snapshot.clone()
            }))
        };
        match self.tx.try_send(msg) {
            Ok(()) => {
                self.owed.clear();
                self.behind_secs = 0.0;
                Ok(())
            }
            Err(TrySendError::Full(_)) => {
                self.owe(&snapshot.events);
                self.behind_secs += dt_secs;
                Ok(())
            }
            Err(TrySendError::Closed(_)) => Err(Gone),
        }
    }

    fn owe(&mut self, events: &[CombatEvent]) {
        self.owed
            .extend(events.iter().filter(|e| e.must_arrive()).cloned());
        if self.owed.len() > MAX_OWED_EVENTS {
            let excess = self.owed.len() - MAX_OWED_EVENTS;
            tracing::warn!(
                excess,
                "Lagging client owes too many events; dropping the oldest"
            );
            self.owed.drain(..excess);
        }
    }
}

#[cfg(test)]
mod tests {
    use rpg_core::ids::{EntityId, ZoneId};

    use super::*;

    fn snapshot(tick: u64, events: Vec<CombatEvent>) -> ServerSnapshot {
        ServerSnapshot {
            tick,
            zone_id: ZoneId::from("ashen_road"),
            entities: Vec::new(),
            events,
        }
    }

    /// A must-arrive event, told apart by its zone name.
    fn discovered(n: u64) -> CombatEvent {
        CombatEvent::WaypointDiscovered {
            entity: EntityId(1),
            zone_id: ZoneId::new(format!("zone_{n}")),
            display_name: String::new(),
            saved: true,
        }
    }

    fn heal() -> CombatEvent {
        CombatEvent::HealingDone {
            source: EntityId(2),
            target: EntityId(1),
            amount: 5.0,
        }
    }

    fn send(link: &mut ClientLink, snap: ServerSnapshot) {
        let shared = Arc::new(ServerMessage::Snapshot(snap.clone()));
        link.send_snapshot(&shared, &snap, 1.0 / 30.0).unwrap();
    }

    fn events_of(msg: &ServerMessage) -> Vec<CombatEvent> {
        match msg {
            ServerMessage::Snapshot(s) => s.events.clone(),
            other => panic!("expected a snapshot, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn events_that_must_arrive_ride_the_next_snapshot_that_fits() {
        let (tx, mut rx) = mpsc::channel(1);
        let mut link = ClientLink::new(tx);
        send(&mut link, snapshot(1, vec![]));
        // Queue full: tick 2 is skipped, but its XP is owed (its damage number is not).
        send(&mut link, snapshot(2, vec![heal(), discovered(10)]));
        rx.recv().await.unwrap();
        send(&mut link, snapshot(3, vec![discovered(5)]));

        let late = rx.recv().await.unwrap();
        assert_eq!(events_of(&late), vec![discovered(10), discovered(5)]);
        assert!(!link.needs_welcome());
    }

    #[tokio::test]
    async fn a_lost_spawn_is_repaired_by_a_fresh_welcome() {
        let (tx, mut rx) = mpsc::channel(1);
        let mut link = ClientLink::new(tx);
        send(&mut link, snapshot(1, vec![]));
        link.send_state(Arc::new(ServerMessage::EntityDespawned {
            entity_id: EntityId(9),
        }))
        .unwrap();
        assert!(link.needs_welcome(), "the despawn did not fit");

        // Still full: no Welcome yet, and the snapshot only banks its loot-type events.
        link.send_welcome(|| unreachable!("no room, so no Welcome is built"), 0.5)
            .unwrap();
        send(&mut link, snapshot(2, vec![discovered(3)]));

        rx.recv().await.unwrap();
        let welcome = ServerMessage::Error {
            code: "welcome".into(),
            message: String::new(),
        };
        link.send_welcome(|| welcome.clone(), 0.5).unwrap();
        assert!(!link.needs_welcome());
        assert_eq!(*rx.recv().await.unwrap(), welcome);

        send(&mut link, snapshot(3, vec![]));
        assert_eq!(events_of(&rx.recv().await.unwrap()), vec![discovered(3)]);
    }

    #[tokio::test]
    async fn a_client_that_never_drains_is_given_up() {
        let (tx, _rx) = mpsc::channel(1);
        let mut link = ClientLink::new(tx);
        let mut tick = 0;
        while !link.gave_up() {
            tick += 1;
            send(&mut link, snapshot(tick, vec![]));
            assert!(tick < 30 * 30, "gives up within the grace period");
        }
        assert!(tick as f32 / 30.0 >= GIVE_UP_AFTER_SECS - 0.1);
    }

    #[tokio::test]
    async fn a_closed_socket_is_reported() {
        let (tx, rx) = mpsc::channel(4);
        drop(rx);
        let mut link = ClientLink::new(tx);
        let snap = snapshot(1, vec![]);
        let shared = Arc::new(ServerMessage::Snapshot(snap.clone()));
        assert_eq!(link.send_snapshot(&shared, &snap, 0.1), Err(Gone));
        assert_eq!(link.send_lossy(Arc::clone(&shared)), Err(Gone));
    }
}
