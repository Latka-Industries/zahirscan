//! Structured data metadata models (CSV, EPUB, HTML, JSON, PDF, columnar,
//! `NumPy`, MATLAB, Matrix Market, HDF5, `NetCDF`, Zarr, PEM, and EML).

pub mod array;
pub mod columnar;
pub mod eml;
pub mod epub;
pub mod hdf5;
pub mod html;
pub mod json;
pub mod jupyter;
pub mod matlab;
pub mod mtx;
pub mod netcdf;
pub mod numpy;
pub mod pdf;
pub mod pem;
pub mod pickle;
pub mod tensor3d;
pub mod tetration;
pub mod zarr;

pub use array::{ArrayLayoutSummary, NpyLayoutSummary};
pub use columnar::{
    ArrowIpcMetadata, AvroMetadata, ColumnStat, ColumnarCommonFields, CsvMetadata,
    MergeColumnStatsInput, OrcMetadata, ParquetMetadata, merge_column_stats,
};
pub use eml::{EmlAttachment, EmlMetadata};
pub use epub::EpubMetadata;
pub use hdf5::{Hdf5DatasetSummary, Hdf5Metadata};
pub use html::{HtmlHeading, HtmlLink, HtmlMetadata};
pub use json::JsonMetadata;
pub use jupyter::{JupyterCellSketch, JupyterMetadata};
pub use matlab::{MatArrayEntrySummary, MatGlobalSummary, MatMetadata, MatStructWalkSummary};
pub use mtx::MtxMetadata;
pub use netcdf::{NetCdfAttributeEntry, NetCdfMetadata, NetCdfVariableSummary};
pub use numpy::{NpyMetadata, NpzMetadata, NpzNpyEntrySummary};
pub use pdf::PdfMetadata;
pub use pem::{PemBlock, PemMetadata};
pub use pickle::PickleMetadata;
pub use tensor3d::{Tensor3DGlobalStats, Tensor3DPlaneStatEntry, Tensor3DPlaneStats};
pub use tetration::{
    MAX_HISTORY_EVENTS_EMITTED, TetCoordAxisSummary, TetDatasetDeclareMeta, TetDatasetSummary,
    TetFileExecutionMeta, TetFileFooterMeta, TetHistoryEventSummary, TetVerifySummary,
    TetrationMetadata,
};
pub use zarr::{ZarrArrayEntrySummary, ZarrMetadata};
