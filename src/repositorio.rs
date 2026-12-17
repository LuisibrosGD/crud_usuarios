use std::fs;
use std::io;
use std::path::PathBuf;

use crate::usuario::Usuario;

/// Guarda los usuarios en memoria y los persiste en un archivo JSON.
///
/// Cada operación que modifica datos (crear, actualizar, eliminar)
/// vuelve a escribir el archivo, así nada se pierde al cerrar el programa.
pub struct Repositorio {
    ruta: PathBuf,
    usuarios: Vec<Usuario>,
}

impl Repositorio {
    /// Carga los usuarios desde `ruta`. Si el archivo no existe, empieza vacío.
    pub fn cargar(ruta: impl Into<PathBuf>) -> Result<Self, String> {
        let ruta = ruta.into();

        let usuarios = match fs::read_to_string(&ruta) {
            Ok(contenido) => serde_json::from_str(&contenido)
                .map_err(|e| format!("El archivo {} está dañado: {e}", ruta.display()))?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("No se pudo leer {}: {e}", ruta.display())),
        };

        Ok(Self { ruta, usuarios })
    }

    /// Escribe todos los usuarios en el archivo JSON.
    fn guardar(&self) -> Result<(), String> {
        let json = serde_json::to_string_pretty(&self.usuarios).map_err(|e| e.to_string())?;
        fs::write(&self.ruta, json)
            .map_err(|e| format!("No se pudo guardar {}: {e}", self.ruta.display()))
    }

    /// Devuelve true si otro usuario (distinto de `excepto_id`) ya usa ese email.
    fn email_en_uso(&self, email: &str, excepto_id: Option<u32>) -> bool {
        self.usuarios
            .iter()
            .any(|u| u.email.eq_ignore_ascii_case(email) && Some(u.id) != excepto_id)
    }

    // ---------- CRUD ----------

    /// CREATE: agrega un usuario nuevo y devuelve su id.
    pub fn crear(&mut self, nombre: String, email: String, edad: u8) -> Result<u32, String> {
        if self.email_en_uso(&email, None) {
            return Err(format!("Ya existe un usuario con el email {email}"));
        }

        // El siguiente id es el mayor existente + 1 (o 1 si no hay usuarios).
        let id = self.usuarios.iter().map(|u| u.id).max().unwrap_or(0) + 1;

        self.usuarios.push(Usuario { id, nombre, email, edad });
        self.guardar()?;
        Ok(id)
    }

    /// READ: todos los usuarios.
    pub fn listar(&self) -> &[Usuario] {
        &self.usuarios
    }

    /// READ: un usuario por id. `Option` = puede que exista o no.
    pub fn buscar(&self, id: u32) -> Option<&Usuario> {
        self.usuarios.iter().find(|u| u.id == id)
    }

    /// UPDATE: reemplaza los datos de un usuario existente.
    pub fn actualizar(
        &mut self,
        id: u32,
        nombre: String,
        email: String,
        edad: u8,
    ) -> Result<(), String> {
        if self.email_en_uso(&email, Some(id)) {
            return Err(format!("Ya existe otro usuario con el email {email}"));
        }

        let usuario = self
            .usuarios
            .iter_mut()
            .find(|u| u.id == id)
            .ok_or(format!("No existe un usuario con id {id}"))?;

        usuario.nombre = nombre;
        usuario.email = email;
        usuario.edad = edad;

        self.guardar()
    }

    /// DELETE: elimina un usuario y lo devuelve.
    pub fn eliminar(&mut self, id: u32) -> Result<Usuario, String> {
        let posicion = self
            .usuarios
            .iter()
            .position(|u| u.id == id)
            .ok_or(format!("No existe un usuario con id {id}"))?;

        let eliminado = self.usuarios.remove(posicion);
        self.guardar()?;
        Ok(eliminado)
    }
}

// Las pruebas se ejecutan con `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    /// Crea un repositorio sobre un archivo temporal único para cada prueba.
    fn repo_temporal(nombre: &str) -> (Repositorio, PathBuf) {
        let ruta = std::env::temp_dir().join(format!("crud_usuarios_test_{nombre}.json"));
        let _ = fs::remove_file(&ruta);
        (Repositorio::cargar(&ruta).unwrap(), ruta)
    }

    #[test]
    fn crear_asigna_ids_consecutivos() {
        let (mut repo, ruta) = repo_temporal("ids");
        assert_eq!(repo.crear("Ana".into(), "ana@mail.com".into(), 30), Ok(1));
        assert_eq!(repo.crear("Luis".into(), "luis@mail.com".into(), 25), Ok(2));
        assert_eq!(repo.listar().len(), 2);
        let _ = fs::remove_file(ruta);
    }

    #[test]
    fn no_permite_emails_repetidos() {
        let (mut repo, ruta) = repo_temporal("email");
        repo.crear("Ana".into(), "ana@mail.com".into(), 30).unwrap();
        assert!(repo.crear("Otra".into(), "ANA@mail.com".into(), 40).is_err());
        let _ = fs::remove_file(ruta);
    }

    #[test]
    fn actualizar_y_eliminar() {
        let (mut repo, ruta) = repo_temporal("actualizar");
        let id = repo.crear("Ana".into(), "ana@mail.com".into(), 30).unwrap();

        repo.actualizar(id, "Ana María".into(), "ana@mail.com".into(), 31).unwrap();
        assert_eq!(repo.buscar(id).unwrap().nombre, "Ana María");
        assert_eq!(repo.buscar(id).unwrap().edad, 31);

        let eliminado = repo.eliminar(id).unwrap();
        assert_eq!(eliminado.id, id);
        assert!(repo.buscar(id).is_none());
        assert!(repo.eliminar(id).is_err());
        let _ = fs::remove_file(ruta);
    }

    #[test]
    fn los_datos_persisten_en_el_archivo() {
        let (mut repo, ruta) = repo_temporal("persistencia");
        repo.crear("Ana".into(), "ana@mail.com".into(), 30).unwrap();

        // Volvemos a cargar desde disco, como si reiniciáramos el programa.
        let recargado = Repositorio::cargar(&ruta).unwrap();
        assert_eq!(recargado.listar(), repo.listar());
        let _ = fs::remove_file(ruta);
    }
}
