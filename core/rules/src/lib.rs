//! Data from files: "if this file is found, read these values (and add it to the files)". A rule
//! names a file in the project folder by its name or part of it, and lists values to read, each
//! selected once in a file ([`Find::Pick`]) and found again the same way in every capture, or made
//! from other values ([`Find::Combine`]). Each value is used in text as `{<key>}`. The same value
//! may be read from several files: the newest file wins, or every different value is kept.
//!
//! * [`model`]: the rule as stored in `rules/<id>.json` (older files are read too, see
//!   [`model::Rule`]).
//! * [`find`]: find a selected value again in a file's text.
//! * [`combine`]: values made from other values ("if the shelf is found, stream_change_shelf").
//! * [`run`]: find the file safely inside the project folder, read it with a size limit, and run
//!   every rule, never failing as a whole because one rule did.
//!
//! Rules only ever read. Nothing here can write, run a program, or leave the project folder.

pub mod check;
pub mod combine;
pub mod error;
pub mod find;
pub mod model;
pub mod run;

pub use check::{check, key_ok};
pub use combine::combine_values;
pub use error::RuleError;
pub use model::{
    Across, Choice, Cond, CondTest, Find, Next, ReadMode, Rule, Several, ValueStep, Which,
    DEFAULT_MAX_BYTES, HARD_MAX_BYTES,
};
pub use run::{peek, run_all, run_rules, FsFiles, Outcome, Peek, ProjectFiles, Report};
