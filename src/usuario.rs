use std::fmt;

use serde::{Deserialize, Serialize};

/// Un usuario del sistema.
///
/// `Serialize` y `Deserialize` (de la librería serde) permiten convertirlo
/// a JSON y leerlo de vuelta sin escribir ese código a mano.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Usuario {
    pub id: u32,
    pub nombre: String,
    pub email: String,
    pub edad: u8,
}

/// Define cómo se ve un usuario al imprimirlo con `println!("{usuario}")`.
impl fmt::Display for Usuario {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(
            f,
            "{:>4} | {:<20} | {:<28} | {:>4}",
            self.id, self.nombre, self.email, self.edad
        )
    }
}
