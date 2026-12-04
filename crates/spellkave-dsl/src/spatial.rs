use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceNodeRef {
    pub node_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaceEdgeRef {
    pub edge_id: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocationDefinitionRef {
    pub location_def_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct H3CellRef {
    pub cell: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileRef {
    pub substrate_id: String,
    pub coordinate_kind_id: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpatialReference {
    PlaceNode(PlaceNodeRef),
    PlaceEdge(PlaceEdgeRef),
    LocationDefinition(LocationDefinitionRef),
    H3Cell(H3CellRef),
    Tile(TileRef),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpatialReferenceValidationError {
    EmptyId { field: &'static str },
    InvalidPlaceNodeId { node_id: String },
    InvalidPlaceEdgeId { edge_id: u64 },
    InvalidH3Cell { value: String },
    UnknownCoordinateKind { coordinate_kind_id: String },
}

/// How the `value` of a `Tile` is written: the closed encoding of an
/// authored coordinate kind. The coordinate kind id is content; the world
/// server and this validator read the encoding of its row, never the id
/// (sk-server ADR-0174 D-2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum TileEncoding {
    /// A decimal, non-zero `u64` H3 cell id.
    H3Cell,
    /// A place node id, `<place_graph_id>/<local_id>`.
    GraphLocal,
}

impl TileEncoding {
    pub const ALL: [TileEncoding; 2] = [Self::H3Cell, Self::GraphLocal];

    /// The wire string an authored `coordinate_kind_definitions.encoding` holds.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::H3Cell => "H3Cell",
            Self::GraphLocal => "GraphLocal",
        }
    }

    /// Parses an authored encoding; `None` for an unknown string.
    pub fn parse(encoding: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|candidate| candidate.as_str() == encoding)
    }
}

/// Validates a spatial reference before it is stored. `tile_encoding`
/// resolves the coordinate kind of a `Tile` to the encoding of its authored
/// row; a kind without a row is refused as unknown.
pub fn validate_spatial_reference_for_insert(
    reference: &SpatialReference,
    tile_encoding: impl Fn(&str) -> Option<TileEncoding>,
) -> Result<(), SpatialReferenceValidationError> {
    match reference {
        SpatialReference::PlaceNode(place_node) => validate_place_node_id(&place_node.node_id),
        SpatialReference::PlaceEdge(place_edge) => {
            if place_edge.edge_id == 0 {
                Err(SpatialReferenceValidationError::InvalidPlaceEdgeId {
                    edge_id: place_edge.edge_id,
                })
            } else {
                Ok(())
            }
        }
        SpatialReference::LocationDefinition(location) => {
            validate_non_empty_id("location_def_id", &location.location_def_id)
        }
        SpatialReference::H3Cell(cell) => validate_h3_cell_value(cell.cell.to_string()),
        SpatialReference::Tile(tile) => {
            validate_non_empty_id("substrate_id", &tile.substrate_id)?;
            match tile_encoding(&tile.coordinate_kind_id) {
                Some(TileEncoding::H3Cell) => validate_h3_cell_value(tile.value.clone()),
                Some(TileEncoding::GraphLocal) => validate_place_node_id(&tile.value),
                None => Err(SpatialReferenceValidationError::UnknownCoordinateKind {
                    coordinate_kind_id: tile.coordinate_kind_id.clone(),
                }),
            }
        }
    }
}

pub fn validate_non_empty_id(
    field: &'static str,
    value: &str,
) -> Result<(), SpatialReferenceValidationError> {
    if value.is_empty() {
        Err(SpatialReferenceValidationError::EmptyId { field })
    } else {
        Ok(())
    }
}

pub fn validate_place_node_id(node_id: &str) -> Result<(), SpatialReferenceValidationError> {
    match node_id.rsplit_once('/') {
        Some((graph, local)) if !graph.is_empty() && !local.is_empty() && !local.contains('/') => {
            Ok(())
        }
        _ => Err(SpatialReferenceValidationError::InvalidPlaceNodeId {
            node_id: node_id.to_string(),
        }),
    }
}

pub fn validate_h3_cell_value(value: String) -> Result<(), SpatialReferenceValidationError> {
    match value.parse::<u64>() {
        Ok(0) | Err(_) => Err(SpatialReferenceValidationError::InvalidH3Cell { value }),
        Ok(_) => Ok(()),
    }
}
