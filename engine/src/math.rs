//! Utilidades vectoriales mínimas usadas por el motor geométrico.

/// Vector tridimensional de precisión simple.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self {
        x: 0.0,
        y: 0.0,
        z: 0.0,
    };

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn scale(self, factor: f32) -> Self {
        Self::new(self.x * factor, self.y * factor, self.z * factor)
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    pub fn length(self) -> f32 {
        self.length_squared().sqrt()
    }

    /// Devuelve el vector normalizado o `None` si su longitud es despreciable.
    pub fn normalize(self) -> Option<Self> {
        let len = self.length();
        if len.is_finite() && len > f32::EPSILON {
            Some(self.scale(1.0 / len))
        } else {
            None
        }
    }

    /// Distancia euclídea al cuadrado.
    pub fn distance_squared(self, other: Self) -> f32 {
        (self - other).length_squared()
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl std::ops::Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl std::ops::Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl From<[f32; 3]> for Vec3 {
    fn from(value: [f32; 3]) -> Self {
        Self::new(value[0], value[1], value[2])
    }
}

impl From<Vec3> for [f32; 3] {
    fn from(value: Vec3) -> Self {
        [value.x, value.y, value.z]
    }
}

/// Caja envolvente alineada con los ejes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    /// Construye la caja envolvente de un buffer plano de posiciones.
    pub fn from_positions(positions: &[f32]) -> Option<Self> {
        if positions.len() < 3 {
            return None;
        }

        let mut min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);

        for chunk in positions.chunks_exact(3) {
            let point = Vec3::new(chunk[0], chunk[1], chunk[2]);
            if !point.is_finite() {
                continue;
            }
            min.x = min.x.min(point.x);
            min.y = min.y.min(point.y);
            min.z = min.z.min(point.z);
            max.x = max.x.max(point.x);
            max.y = max.y.max(point.y);
            max.z = max.z.max(point.z);
        }

        if min.x.is_finite() && max.x.is_finite() {
            Some(Self { min, max })
        } else {
            None
        }
    }

    pub fn size(self) -> Vec3 {
        self.max - self.min
    }

    pub fn center(self) -> Vec3 {
        (self.min + self.max).scale(0.5)
    }

    pub fn is_finite(self) -> bool {
        self.min.is_finite() && self.max.is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, Vec3};

    #[test]
    fn vector_operations_are_consistent() {
        let a = Vec3::new(1.0, 0.0, 0.0);
        let b = Vec3::new(0.0, 1.0, 0.0);
        let cross = a.cross(b);
        assert_eq!(cross, Vec3::new(0.0, 0.0, 1.0));
        assert_eq!(a.dot(b), 0.0);
        assert_eq!(cross.normalize(), Some(cross));
        assert_eq!(Vec3::ZERO.normalize(), None);
    }

    #[test]
    fn bounds_cover_all_points() {
        let positions = [0.0, -1.0, 2.0, 4.0, 3.0, -2.0];
        let bounds = Bounds::from_positions(&positions).expect("debe haber caja");
        assert_eq!(bounds.min, Vec3::new(0.0, -1.0, -2.0));
        assert_eq!(bounds.max, Vec3::new(4.0, 3.0, 2.0));
        assert_eq!(bounds.size(), Vec3::new(4.0, 4.0, 4.0));
    }

    #[test]
    fn bounds_of_empty_positions_is_none() {
        assert!(Bounds::from_positions(&[]).is_none());
    }
}
