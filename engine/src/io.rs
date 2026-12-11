//! Importadores y exportadores de mallas.
//!
//! Formatos soportados de entrada: STL binario, STL ASCII, OBJ, PLY ASCII,
//! PLY binario little-endian y GLB (glTF 2.0 embebido).
//! Formatos de salida: STL binario, STL ASCII y OBJ.

use crate::math::Vec3;
use crate::mesh::{MeshBuffer, MeshError};
use std::fmt;

/// Error producido al importar un archivo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportError {
    message: String,
}

impl ImportError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for ImportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for ImportError {}

impl From<MeshError> for ImportError {
    fn from(value: MeshError) -> Self {
        Self::new(value.to_string())
    }
}

fn invalid(message: impl Into<String>) -> ImportError {
    ImportError::new(message)
}

fn finish(positions: Vec<f32>, indices: Vec<u32>) -> Result<MeshBuffer, ImportError> {
    if indices.is_empty() {
        return Err(invalid("el archivo no contiene triángulos"));
    }
    MeshBuffer::from_parts(positions, indices).map_err(ImportError::from)
}

// ---------------------------------------------------------------------------
// STL
// ---------------------------------------------------------------------------

/// Importa un STL binario o ASCII detectando el contenedor por su estructura.
pub fn import_stl(bytes: &[u8]) -> Result<MeshBuffer, ImportError> {
    if bytes.len() >= 84 {
        let triangle_count = read_u32_le(bytes, 80).unwrap_or(0) as usize;
        let expected = 84usize.saturating_add(triangle_count.saturating_mul(50));
        if expected <= bytes.len() && (expected == bytes.len() || !starts_with_solid(bytes)) {
            return import_stl_binary(bytes, triangle_count);
        }
    }
    import_stl_ascii(bytes)
}

fn starts_with_solid(bytes: &[u8]) -> bool {
    bytes
        .get(..5)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case(b"solid"))
}

fn import_stl_binary(bytes: &[u8], triangle_count: usize) -> Result<MeshBuffer, ImportError> {
    let required = 84usize
        .checked_add(triangle_count.saturating_mul(50))
        .ok_or_else(|| invalid("cabecera STL corrupta"))?;
    if required > bytes.len() {
        return Err(invalid("el STL binario está truncado"));
    }

    let mut positions = Vec::with_capacity(triangle_count * 9);
    let mut indices = Vec::with_capacity(triangle_count * 3);
    for triangle in 0..triangle_count {
        let base = 84 + triangle * 50 + 12; // omite la normal de la faceta
        for vertex in 0..3 {
            let offset = base + vertex * 12;
            let x = read_f32_le(bytes, offset).ok_or_else(|| invalid("vértice STL truncado"))?;
            let y =
                read_f32_le(bytes, offset + 4).ok_or_else(|| invalid("vértice STL truncado"))?;
            let z =
                read_f32_le(bytes, offset + 8).ok_or_else(|| invalid("vértice STL truncado"))?;
            if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                return Err(invalid("el STL contiene coordenadas no finitas"));
            }
            positions.extend_from_slice(&[x, y, z]);
        }
        let base_index = (triangle * 3) as u32;
        indices.extend_from_slice(&[base_index, base_index + 1, base_index + 2]);
    }

    finish(positions, indices)
}

fn import_stl_ascii(bytes: &[u8]) -> Result<MeshBuffer, ImportError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| invalid("el STL ASCII no es texto UTF-8 válido"))?;
    let mut vertices: Vec<Vec3> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for line in text.lines() {
        let mut tokens = line.split_whitespace();
        if tokens.next() != Some("vertex") {
            continue;
        }
        let x = parse_f32(tokens.next(), "coordenada X STL")?;
        let y = parse_f32(tokens.next(), "coordenada Y STL")?;
        let z = parse_f32(tokens.next(), "coordenada Z STL")?;
        if !x.is_finite() || !y.is_finite() || !z.is_finite() {
            return Err(invalid("el STL ASCII contiene coordenadas no finitas"));
        }
        vertices.push(Vec3::new(x, y, z));
        if vertices.len().is_multiple_of(3) {
            let base = (vertices.len() - 3) as u32;
            indices.extend_from_slice(&[base, base + 1, base + 2]);
        }
    }

    if !vertices.len().is_multiple_of(3) {
        return Err(invalid("el STL ASCII contiene un triángulo incompleto"));
    }
    if indices.is_empty() {
        return Err(invalid("el archivo no contiene triángulos"));
    }
    MeshBuffer::from_triangles(&vertices, &indices).map_err(ImportError::from)
}

// ---------------------------------------------------------------------------
// OBJ
// ---------------------------------------------------------------------------

/// Importa un OBJ de texto y triangula los polígonos con abanico.
pub fn import_obj(bytes: &[u8]) -> Result<MeshBuffer, ImportError> {
    let text =
        std::str::from_utf8(bytes).map_err(|_| invalid("el OBJ no es texto UTF-8 válido"))?;
    let mut positions: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let mut tokens = line.split_whitespace();
        match tokens.next() {
            Some("v") => {
                let x = parse_f32(tokens.next(), "coordenada X OBJ")?;
                let y = parse_f32(tokens.next(), "coordenada Y OBJ")?;
                let z = parse_f32(tokens.next(), "coordenada Z OBJ")?;
                if !x.is_finite() || !y.is_finite() || !z.is_finite() {
                    return Err(invalid("el OBJ contiene coordenadas no finitas"));
                }
                positions.extend_from_slice(&[x, y, z]);
            }
            Some("f") => {
                let vertex_count = positions.len() / 3;
                let mut face: Vec<u32> = Vec::new();
                for token in tokens {
                    let index_token = token.split('/').next().unwrap_or("");
                    let parsed: i64 = index_token
                        .parse()
                        .map_err(|_| invalid(format!("índice de cara OBJ inválido: {token}")))?;
                    let resolved = if parsed < 0 {
                        vertex_count as i64 + parsed
                    } else if parsed > 0 {
                        parsed - 1
                    } else {
                        return Err(invalid("el OBJ usa el índice cero, no permitido"));
                    };
                    if resolved < 0 || resolved as usize >= vertex_count {
                        return Err(invalid(format!(
                            "índice OBJ {parsed} fuera de rango ({vertex_count} vértices)"
                        )));
                    }
                    face.push(resolved as u32);
                }
                if face.len() < 3 {
                    return Err(invalid("una cara OBJ tiene menos de 3 vértices"));
                }
                for i in 1..face.len() - 1 {
                    indices.extend_from_slice(&[face[0], face[i], face[i + 1]]);
                }
            }
            _ => {}
        }
    }

    finish(positions, indices)
}

// ---------------------------------------------------------------------------
// PLY
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlyFormat {
    Ascii,
    BinaryLittleEndian,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PlyType {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl PlyType {
    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "char" | "int8" => Self::I8,
            "uchar" | "uint8" => Self::U8,
            "short" | "int16" => Self::I16,
            "ushort" | "uint16" => Self::U16,
            "int" | "int32" => Self::I32,
            "uint" | "uint32" => Self::U32,
            "float" | "float32" => Self::F32,
            "double" | "float64" => Self::F64,
            _ => return None,
        })
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

struct PlyHeader {
    format: PlyFormat,
    vertex_count: usize,
    face_count: usize,
    vertex_properties: Vec<(String, PlyType)>,
    face_count_type: PlyType,
    face_index_type: PlyType,
    body_offset: usize,
}

fn parse_ply_header(bytes: &[u8]) -> Result<PlyHeader, ImportError> {
    let marker = b"end_header";
    let marker_start = bytes
        .windows(marker.len())
        .position(|window| window == marker)
        .ok_or_else(|| invalid("el PLY no tiene cabecera end_header"))?;
    let header_text = std::str::from_utf8(&bytes[..marker_start])
        .map_err(|_| invalid("la cabecera PLY no es texto válido"))?;

    let mut body_offset = marker_start + marker.len();
    if bytes.get(body_offset) == Some(&b'\r') {
        body_offset += 1;
    }
    if bytes.get(body_offset) == Some(&b'\n') {
        body_offset += 1;
    }

    let mut format: Option<PlyFormat> = None;
    let mut vertex_count: Option<usize> = None;
    let mut face_count: Option<usize> = None;
    let mut vertex_properties: Vec<(String, PlyType)> = Vec::new();
    let mut face_count_type: Option<PlyType> = None;
    let mut face_index_type: Option<PlyType> = None;
    let mut current_element: Option<String> = None;
    let mut saw_ply = false;

    for line in header_text.lines() {
        let mut tokens = line.split_whitespace();
        let Some(keyword) = tokens.next() else {
            continue;
        };
        match keyword {
            "ply" => saw_ply = true,
            "format" => {
                let name = tokens.next().unwrap_or("");
                format = Some(match name {
                    "ascii" => PlyFormat::Ascii,
                    "binary_little_endian" => PlyFormat::BinaryLittleEndian,
                    other => return Err(invalid(format!("formato PLY no soportado: {other}"))),
                });
            }
            "element" => {
                let name = tokens.next().unwrap_or("").to_string();
                let count: usize = tokens
                    .next()
                    .and_then(|value| value.parse().ok())
                    .ok_or_else(|| invalid("elemento PLY sin conteo válido"))?;
                match name.as_str() {
                    "vertex" => vertex_count = Some(count),
                    "face" => face_count = Some(count),
                    other => return Err(invalid(format!("elemento PLY no soportado: {other}"))),
                }
                current_element = Some(name);
            }
            "property" => {
                let Some(element) = current_element.as_deref() else {
                    return Err(invalid("propiedad PLY fuera de un elemento"));
                };
                let first = tokens.next().unwrap_or("");
                if first == "list" {
                    if element == "face" {
                        let count_type = tokens.next().and_then(PlyType::parse);
                        let index_type = tokens.next().and_then(PlyType::parse);
                        let name = tokens.next().unwrap_or("");
                        if name != "vertex_indices" && name != "vertex_index" {
                            return Err(invalid("lista PLY de caras no reconocida"));
                        }
                        face_count_type =
                            Some(count_type.ok_or_else(|| invalid("tipo de conteo PLY inválido"))?);
                        face_index_type =
                            Some(index_type.ok_or_else(|| invalid("tipo de índice PLY inválido"))?);
                    }
                } else {
                    let ply_type = PlyType::parse(first)
                        .ok_or_else(|| invalid(format!("tipo PLY no soportado: {first}")))?;
                    let name = tokens.next().unwrap_or("").to_string();
                    if element == "vertex" {
                        vertex_properties.push((name, ply_type));
                    }
                }
            }
            _ => {}
        }
    }

    if !saw_ply {
        return Err(invalid("el archivo no es un PLY válido"));
    }

    Ok(PlyHeader {
        format: format.ok_or_else(|| invalid("el PLY no declara formato"))?,
        vertex_count: vertex_count.unwrap_or(0),
        face_count: face_count.unwrap_or(0),
        vertex_properties,
        face_count_type: face_count_type
            .ok_or_else(|| invalid("el PLY no declara la lista de índices de cara"))?,
        face_index_type: face_index_type
            .ok_or_else(|| invalid("el PLY no declara el tipo de índice de cara"))?,
        body_offset,
    })
}

/// Importa un PLY ASCII o binario little-endian.
pub fn import_ply(bytes: &[u8]) -> Result<MeshBuffer, ImportError> {
    let header = parse_ply_header(bytes)?;
    if header.vertex_count == 0 {
        return Err(invalid("el PLY no contiene vértices"));
    }

    let positions = match header.format {
        PlyFormat::Ascii => parse_ply_ascii_vertices(bytes, &header)?,
        PlyFormat::BinaryLittleEndian => parse_ply_binary_vertices(bytes, &header)?,
    };
    let indices = match header.format {
        PlyFormat::Ascii => parse_ply_ascii_faces(bytes, &header)?,
        PlyFormat::BinaryLittleEndian => parse_ply_binary_faces(bytes, &header)?,
    };

    finish(positions, indices)
}

fn ply_vertex_offsets(header: &PlyHeader) -> (Vec<usize>, usize) {
    let mut offsets = Vec::with_capacity(header.vertex_properties.len());
    let mut offset = 0usize;
    for (_, ply_type) in &header.vertex_properties {
        offsets.push(offset);
        offset += ply_type.size();
    }
    (offsets, offset)
}

fn parse_ply_ascii_vertices(bytes: &[u8], header: &PlyHeader) -> Result<Vec<f32>, ImportError> {
    let body = std::str::from_utf8(&bytes[header.body_offset..])
        .map_err(|_| invalid("el cuerpo PLY ASCII no es texto válido"))?;
    let mut tokens = body.split_whitespace();
    let position_indices: Vec<usize> = ["x", "y", "z"]
        .iter()
        .map(|axis| {
            header
                .vertex_properties
                .iter()
                .position(|(name, _)| name == axis)
                .ok_or_else(|| invalid(format!("el PLY no declara la propiedad {axis}")))
        })
        .collect::<Result<_, _>>()?;

    let mut positions = Vec::with_capacity(header.vertex_count * 3);
    for _ in 0..header.vertex_count {
        let mut coords = [0.0f32; 3];
        for (property_index, (_, ply_type)) in header.vertex_properties.iter().enumerate() {
            let token = tokens
                .next()
                .ok_or_else(|| invalid("vértices PLY ASCII incompletos"))?;
            let value = token
                .parse::<f64>()
                .map_err(|_| invalid(format!("valor PLY inválido: {token}")))?;
            if let Some(axis) = position_indices
                .iter()
                .position(|&index| index == property_index)
            {
                coords[axis] = value as f32;
            }
            let _ = ply_type;
        }
        positions.extend_from_slice(&coords);
    }
    Ok(positions)
}

fn parse_ply_ascii_faces(bytes: &[u8], header: &PlyHeader) -> Result<Vec<u32>, ImportError> {
    let body = std::str::from_utf8(&bytes[header.body_offset..])
        .map_err(|_| invalid("el cuerpo PLY ASCII no es texto válido"))?;
    let mut tokens = body.split_whitespace();
    // Consume las líneas de vértices ya leídas.
    for _ in 0..header.vertex_count * header.vertex_properties.len() {
        tokens.next();
    }

    let mut indices = Vec::new();
    for _ in 0..header.face_count {
        let count: usize = tokens
            .next()
            .and_then(|value| value.parse().ok())
            .ok_or_else(|| invalid("cara PLY ASCII sin conteo"))?;
        let mut face = Vec::with_capacity(count);
        for _ in 0..count {
            let index: usize = tokens
                .next()
                .and_then(|value| value.parse().ok())
                .ok_or_else(|| invalid("cara PLY ASCII con índice inválido"))?;
            if index >= header.vertex_count {
                return Err(invalid("índice de cara PLY fuera de rango"));
            }
            face.push(index as u32);
        }
        if face.len() >= 3 {
            for i in 1..face.len() - 1 {
                indices.extend_from_slice(&[face[0], face[i], face[i + 1]]);
            }
        }
    }
    Ok(indices)
}

fn parse_ply_binary_vertices(bytes: &[u8], header: &PlyHeader) -> Result<Vec<f32>, ImportError> {
    let body = &bytes[header.body_offset..];
    let (offsets, stride) = ply_vertex_offsets(header);
    let position_indices: Vec<usize> = ["x", "y", "z"]
        .iter()
        .map(|axis| {
            header
                .vertex_properties
                .iter()
                .position(|(name, _)| name == axis)
                .ok_or_else(|| invalid(format!("el PLY no declara la propiedad {axis}")))
        })
        .collect::<Result<_, _>>()?;

    let mut positions = Vec::with_capacity(header.vertex_count * 3);
    for vertex in 0..header.vertex_count {
        let base = vertex
            .checked_mul(stride)
            .ok_or_else(|| invalid("desbordamiento al leer vértices PLY"))?;
        let mut coords = [0.0f32; 3];
        for (property_index, (_, ply_type)) in header.vertex_properties.iter().enumerate() {
            let value = read_ply_number(body, base + offsets[property_index], *ply_type)?;
            if let Some(axis) = position_indices
                .iter()
                .position(|&index| index == property_index)
            {
                coords[axis] = value as f32;
            }
        }
        positions.extend_from_slice(&coords);
    }
    Ok(positions)
}

fn parse_ply_binary_faces(bytes: &[u8], header: &PlyHeader) -> Result<Vec<u32>, ImportError> {
    let body = &bytes[header.body_offset..];
    let (_, stride) = ply_vertex_offsets(header);
    let mut offset = header
        .vertex_count
        .checked_mul(stride)
        .ok_or_else(|| invalid("tamaño PLY desbordado"))?;

    let mut indices = Vec::new();
    for _ in 0..header.face_count {
        let count = read_ply_number(body, offset, header.face_count_type)?;
        offset += header.face_count_type.size();
        let count = count as usize;
        let mut face = Vec::with_capacity(count);
        for _ in 0..count {
            let value = read_ply_number(body, offset, header.face_index_type)?;
            offset += header.face_index_type.size();
            if value < 0.0 || value.fract() != 0.0 || value as usize >= header.vertex_count {
                return Err(invalid("índice de cara PLY inválido"));
            }
            face.push(value as u32);
        }
        if face.len() >= 3 {
            for i in 1..face.len() - 1 {
                indices.extend_from_slice(&[face[0], face[i], face[i + 1]]);
            }
        }
    }
    Ok(indices)
}

fn read_ply_number(data: &[u8], offset: usize, ply_type: PlyType) -> Result<f64, ImportError> {
    let size = ply_type.size();
    let chunk = data
        .get(offset..offset + size)
        .ok_or_else(|| invalid("el PLY binario está truncado"))?;
    Ok(match ply_type {
        PlyType::I8 => chunk[0] as i8 as f64,
        PlyType::U8 => chunk[0] as f64,
        PlyType::I16 => i16::from_le_bytes([chunk[0], chunk[1]]) as f64,
        PlyType::U16 => u16::from_le_bytes([chunk[0], chunk[1]]) as f64,
        PlyType::I32 => i32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64,
        PlyType::U32 => u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64,
        PlyType::F32 => f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64,
        PlyType::F64 => f64::from_le_bytes([
            chunk[0], chunk[1], chunk[2], chunk[3], chunk[4], chunk[5], chunk[6], chunk[7],
        ]),
    })
}

// ---------------------------------------------------------------------------
// GLB
// ---------------------------------------------------------------------------

const GLB_MAGIC: u32 = 0x4654_6C67; // "glTF"
const GLB_JSON_CHUNK: u32 = 0x4E4F_534A; // "JSON"
const GLB_BIN_CHUNK: u32 = 0x004E_4942; // "BIN\0"

struct AccessorData {
    components: usize,
    values: Vec<f64>,
}

/// Importa un GLB embebido con primitivas triangulares.
///
/// Se leen las mallas del JSON y su buffer binario. No se aplican las
/// transformaciones de nodo ni se soportan buffers externos o accessors sparse.
pub fn import_glb(bytes: &[u8]) -> Result<MeshBuffer, ImportError> {
    if bytes.len() < 12 {
        return Err(invalid("el GLB es demasiado corto"));
    }
    let magic = read_u32_le(bytes, 0).ok_or_else(|| invalid("cabecera GLB inválida"))?;
    let version = read_u32_le(bytes, 4).ok_or_else(|| invalid("cabecera GLB inválida"))?;
    if magic != GLB_MAGIC {
        return Err(invalid("firma GLB incorrecta"));
    }
    if version != 2 {
        return Err(invalid(format!("versión GLB no soportada: {version}")));
    }

    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: Option<&[u8]> = None;
    let mut offset = 12usize;
    while offset + 8 <= bytes.len() {
        let length =
            read_u32_le(bytes, offset).ok_or_else(|| invalid("chunk GLB inválido"))? as usize;
        let chunk_type =
            read_u32_le(bytes, offset + 4).ok_or_else(|| invalid("chunk GLB inválido"))?;
        let start = offset + 8;
        let end = start
            .checked_add(length)
            .ok_or_else(|| invalid("longitud de chunk GLB desbordada"))?;
        let data = bytes
            .get(start..end)
            .ok_or_else(|| invalid("chunk GLB truncado"))?;
        match chunk_type {
            GLB_JSON_CHUNK => json_chunk = Some(data),
            GLB_BIN_CHUNK => bin_chunk = Some(data),
            _ => {}
        }
        offset = end;
    }

    let json_bytes = json_chunk.ok_or_else(|| invalid("el GLB no tiene chunk JSON"))?;
    let json: serde_json::Value = serde_json::from_slice(json_bytes)
        .map_err(|error| invalid(format!("JSON GLB inválido: {error}")))?;
    let bin = bin_chunk.ok_or_else(|| invalid("el GLB no tiene buffer binario embebido"))?;

    let meshes = json
        .get("meshes")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("el GLB no declara mallas"))?;

    let mut positions: Vec<f32> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    for mesh in meshes {
        let Some(primitives) = mesh.get("primitives").and_then(|value| value.as_array()) else {
            continue;
        };
        for primitive in primitives {
            let mode = primitive
                .get("mode")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(4);
            if mode != 4 {
                return Err(invalid(format!(
                    "modo de primitiva GLB no soportado: {mode}"
                )));
            }
            let position_accessor = primitive
                .get("attributes")
                .and_then(|attributes| attributes.get("POSITION"))
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| invalid("primitiva GLB sin atributo POSITION"))?;
            let position_data = read_glb_accessor(&json, bin, position_accessor as usize)?;
            if position_data.components != 3 {
                return Err(invalid("POSITION GLB no es VEC3"));
            }
            let vertex_base = positions.len() / 3;
            for value in &position_data.values {
                positions.push(*value as f32);
            }
            let vertex_count = position_data.values.len() / 3;

            match primitive.get("indices").and_then(serde_json::Value::as_u64) {
                Some(index_accessor) => {
                    let index_data = read_glb_accessor(&json, bin, index_accessor as usize)?;
                    if index_data.components != 1 {
                        return Err(invalid("accessor de índices GLB no es escalar"));
                    }
                    for value in &index_data.values {
                        if *value < 0.0 || value.fract() != 0.0 {
                            return Err(invalid("índice GLB inválido"));
                        }
                        let index = *value as u64;
                        if index >= vertex_count as u64 {
                            return Err(invalid("índice GLB fuera de rango"));
                        }
                        indices.push(vertex_base as u32 + index as u32);
                    }
                }
                None => {
                    for vertex in 0..vertex_count {
                        indices.push(vertex_base as u32 + vertex as u32);
                    }
                }
            }
        }
    }

    finish(positions, indices)
}

fn read_glb_accessor(
    json: &serde_json::Value,
    bin: &[u8],
    accessor_index: usize,
) -> Result<AccessorData, ImportError> {
    let accessors = json
        .get("accessors")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("el GLB no declara accessors"))?;
    let accessor = accessors
        .get(accessor_index)
        .ok_or_else(|| invalid(format!("accessor GLB {accessor_index} inexistente")))?;
    if accessor.get("sparse").is_some() {
        return Err(invalid("accessors sparse no soportados"));
    }

    let component_type = json_u64(accessor, "componentType")?
        .try_into()
        .map_err(|_| invalid("componentType GLB inválido"))?;
    let (component_count, component_size) = match (json_str(accessor, "type")?, component_type) {
        ("SCALAR", 5120) => (1, 1),
        ("SCALAR", 5121) => (1, 1),
        ("SCALAR", 5122) => (1, 2),
        ("SCALAR", 5123) => (1, 2),
        ("SCALAR", 5125) => (1, 4),
        ("SCALAR", 5126) => (1, 4),
        ("VEC2", 5126) => (2, 4),
        ("VEC3", 5126) => (3, 4),
        ("VEC4", 5126) => (4, 4),
        (kind, component) => {
            return Err(invalid(format!(
                "tipo GLB no soportado: {kind}/{component}"
            )))
        }
    };
    let count = json_u64(accessor, "count")? as usize;

    let buffer_view_index = json_u64(accessor, "bufferView")? as usize;
    let views = json
        .get("bufferViews")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| invalid("el GLB no declara bufferViews"))?;
    let view = views
        .get(buffer_view_index)
        .ok_or_else(|| invalid("bufferView GLB inexistente"))?;
    let buffer_index = view
        .get("buffer")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    if buffer_index != 0 {
        return Err(invalid("solo se soporta el buffer 0 embebido del GLB"));
    }

    let view_offset = view
        .get("byteOffset")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;
    let accessor_offset = accessor
        .get("byteOffset")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0) as usize;
    let stride = view
        .get("byteStride")
        .and_then(serde_json::Value::as_u64)
        .map(|value| value as usize)
        .unwrap_or(component_size * component_count);
    let base = view_offset
        .checked_add(accessor_offset)
        .ok_or_else(|| invalid("offset GLB desbordado"))?;

    let mut values = Vec::with_capacity(count * component_count);
    for element in 0..count {
        for component in 0..component_count {
            let offset = base
                .checked_add(element * stride)
                .and_then(|value| value.checked_add(component * component_size))
                .ok_or_else(|| invalid("offset GLB desbordado"))?;
            let chunk = bin
                .get(offset..offset + component_size)
                .ok_or_else(|| invalid("accessor GLB fuera del buffer"))?;
            let value = match component_type {
                5120 => chunk[0] as i8 as f64,
                5121 => chunk[0] as f64,
                5122 => i16::from_le_bytes([chunk[0], chunk[1]]) as f64,
                5123 => u16::from_le_bytes([chunk[0], chunk[1]]) as f64,
                5125 => u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64,
                5126 => f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]) as f64,
                other => return Err(invalid(format!("componentType GLB {other} inválido"))),
            };
            values.push(value);
        }
    }

    Ok(AccessorData {
        components: component_count,
        values,
    })
}

fn json_u64(value: &serde_json::Value, key: &str) -> Result<u64, ImportError> {
    value
        .get(key)
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| invalid(format!("campo GLB {key} ausente o inválido")))
}

fn json_str<'a>(value: &'a serde_json::Value, key: &str) -> Result<&'a str, ImportError> {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| invalid(format!("campo GLB {key} ausente o inválido")))
}

// ---------------------------------------------------------------------------
// Exportadores
// ---------------------------------------------------------------------------

/// Exporta a STL binario.
pub fn export_stl_binary(mesh: &MeshBuffer) -> Vec<u8> {
    let triangle_count = mesh.triangle_count();
    let mut out = Vec::with_capacity(84 + triangle_count * 50);
    let mut header = [0u8; 80];
    let label = b"MeshPulse binary STL";
    header[..label.len()].copy_from_slice(label);
    out.extend_from_slice(&header);
    out.extend_from_slice(&(triangle_count as u32).to_le_bytes());

    for triangle in mesh.indices.chunks_exact(3) {
        let (Some(a), Some(b), Some(c)) = (
            mesh.vertex(triangle[0]),
            mesh.vertex(triangle[1]),
            mesh.vertex(triangle[2]),
        ) else {
            continue;
        };
        let normal = (b - a).cross(c - a).normalize().unwrap_or(Vec3::ZERO);
        for value in [normal.x, normal.y, normal.z] {
            out.extend_from_slice(&value.to_le_bytes());
        }
        for vertex in [a, b, c] {
            for value in [vertex.x, vertex.y, vertex.z] {
                out.extend_from_slice(&value.to_le_bytes());
            }
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out
}

/// Exporta a STL ASCII.
pub fn export_stl_ascii(mesh: &MeshBuffer) -> String {
    let mut out = String::from("solid meshpulse\n");
    for triangle in mesh.indices.chunks_exact(3) {
        let (Some(a), Some(b), Some(c)) = (
            mesh.vertex(triangle[0]),
            mesh.vertex(triangle[1]),
            mesh.vertex(triangle[2]),
        ) else {
            continue;
        };
        let normal = (b - a).cross(c - a).normalize().unwrap_or(Vec3::ZERO);
        out.push_str(&format!(
            "  facet normal {} {} {}\n    outer loop\n",
            normal.x, normal.y, normal.z
        ));
        for vertex in [a, b, c] {
            out.push_str(&format!(
                "      vertex {} {} {}\n",
                vertex.x, vertex.y, vertex.z
            ));
        }
        out.push_str("    endloop\n  endfacet\n");
    }
    out.push_str("endsolid meshpulse\n");
    out
}

/// Exporta a OBJ de texto con vértices y caras triangulares.
pub fn export_obj(mesh: &MeshBuffer) -> String {
    let mut out = String::from("# MeshPulse OBJ export\n");
    for chunk in mesh.positions.chunks_exact(3) {
        out.push_str(&format!("v {} {} {}\n", chunk[0], chunk[1], chunk[2]));
    }
    for triangle in mesh.indices.chunks_exact(3) {
        out.push_str(&format!(
            "f {} {} {}\n",
            triangle[0] + 1,
            triangle[1] + 1,
            triangle[2] + 1
        ));
    }
    out
}

// ---------------------------------------------------------------------------
// Utilidades de lectura
// ---------------------------------------------------------------------------

fn read_u32_le(bytes: &[u8], offset: usize) -> Option<u32> {
    let chunk = bytes.get(offset..offset + 4)?;
    Some(u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
}

fn read_f32_le(bytes: &[u8], offset: usize) -> Option<f32> {
    let chunk = bytes.get(offset..offset + 4)?;
    Some(f32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]))
}

fn parse_f32(token: Option<&str>, label: &str) -> Result<f32, ImportError> {
    let token = token.ok_or_else(|| invalid(format!("falta {label}")))?;
    token
        .parse::<f32>()
        .map_err(|_| invalid(format!("{label} inválida: {token}")))
}
