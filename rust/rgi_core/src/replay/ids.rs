use std::fmt::Display;

use crate::Sha256;

#[derive(
	Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct RgiChecksum(pub Sha256);

impl Display for RgiChecksum {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		self.0.fmt(f)
	}
}

/// Charts (i.e., what the user played) are identified by sha256(gameplay file). This ties in nicely with
/// backbeat, which allows you to look up chart data by e.g. sha256, allowing you to easily combine input files
/// with chart files.
#[derive(
	Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
pub struct ChartId(pub Sha256);

impl Display for ChartId {
	fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
		self.0.fmt(f)
	}
}
