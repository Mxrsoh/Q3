//! Q3 : cœur métier, indépendant de l'interface.
//!
//! - [`ac`] : structures de la mémoire partagée d'Assetto Corsa ;
//! - [`shm`] : lecture de cette mémoire (Windows) ;
//! - [`recorder`] : découpage en tours, validité, secteurs ;
//! - [`resample`] : télémétrie rééchantillonnée par distance ;
//! - [`sim`] : simulateur de session ;
//! - [`setup`] : empreinte des fichiers de setup ;
//! - [`content`] : voitures, circuits et météos installés ;
//! - [`launch`] : fichiers de lancement d'une session d'événement ;
//! - [`track_map`] : plan du circuit (axe et largeur de piste) depuis la ligne d'IA.

pub mod ac;
pub mod content;
pub mod frame;
pub mod launch;
pub mod recorder;
pub mod resample;
pub mod setup;
pub mod shm;
pub mod sim;
pub mod track_map;

pub use frame::{Aids, Frame, GameStatus};
pub use recorder::{LapConditions, LapKind, LapRecord, LapRecorder, RecorderConfig};
pub use resample::Telemetry;
pub use shm::{AcSource, FrameSource};
