use std::fmt;

/// Un usuario del sistema.
///
/// Ya no necesitamos `Serialize`/`Deserialize` (serde): antes los usábamos
/// para convertir a JSON, pero ahora los datos viven en SQLite y los leemos
/// columna por columna en `repositorio.rs`.
#[derive(Debug, Clone, PartialEq)]
pub struct Usuario {
    pub id: u32,
    pub nombre: String,
    pub email: String,
    pub edad: u8,
}

/// Define cómo se ve un usuario al imprimirlo con `{usuario}`.
/// Lo usa `inquire` para mostrar cada usuario en la lista de selección.
impl fmt::Display for Usuario {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "#{} {} <{}>", self.id, self.nombre, self.email)
    }
}
