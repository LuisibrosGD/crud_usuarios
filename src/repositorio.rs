use std::fmt;
use std::path::Path;

use rusqlite::{Connection, ErrorCode, OptionalExtension, Row, params};

use crate::usuario::Usuario;

// ---------- Errores propios ----------

/// Todo lo que puede salir mal al usar el repositorio.
///
/// En Rust un `enum` puede cargar datos en cada variante. Así el que llama
/// puede hacer `match` y reaccionar distinto a cada error (parecido a tener
/// excepciones tipadas en Java/Spring, pero el compilador te obliga a
/// considerarlas todas).
#[derive(Debug, PartialEq)]
pub enum ErrorRepo {
    /// Ya existe otro usuario con ese email (violación del UNIQUE).
    EmailRepetido,
    /// No hay ningún usuario con ese id.
    NoExiste(u32),
    /// Cualquier otro error de SQLite (guardamos su mensaje).
    BaseDeDatos(String),
}

/// Cómo se muestra cada error al usuario con `{e}`.
impl fmt::Display for ErrorRepo {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            ErrorRepo::EmailRepetido => write!(f, "Ya existe un usuario con ese email"),
            ErrorRepo::NoExiste(id) => write!(f, "No existe un usuario con id {id}"),
            ErrorRepo::BaseDeDatos(msg) => write!(f, "Error de base de datos: {msg}"),
        }
    }
}

/// Marca `ErrorRepo` como un error "oficial" de Rust (como `extends Exception`).
impl std::error::Error for ErrorRepo {}

/// `From` enseña a Rust a convertir un error de rusqlite en un `ErrorRepo`.
/// Gracias a esto, el operador `?` hace la conversión solo: si una consulta
/// falla, `?` llama a `ErrorRepo::from(error)` y sale de la función.
impl From<rusqlite::Error> for ErrorRepo {
    fn from(error: rusqlite::Error) -> Self {
        match &error {
            // Código extendido de SQLite para "violó una restricción UNIQUE".
            // Como solo el email es UNIQUE (el id lo pone la base), es el email.
            rusqlite::Error::SqliteFailure(e, _)
                if e.code == ErrorCode::ConstraintViolation
                    && e.extended_code.get() == rusqlite::ffi::SQLITE_CONSTRAINT_UNIQUE =>
            {
                ErrorRepo::EmailRepetido
            }
            _ => ErrorRepo::BaseDeDatos(error.to_string()),
        }
    }
}

// ---------- Orden y estadísticas ----------

/// Criterios de orden para los listados.
///
/// En SQL, `ORDER BY` NO acepta parámetros (`?1`): el nombre de la columna es
/// parte de la "estructura" de la consulta, no un valor. Para no tener que
/// pegar texto del usuario dentro del SQL (lo que permitiría inyección SQL),
/// usamos un `enum`: cada variante se traduce a un fragmento fijo que
/// escribimos nosotros. El usuario solo puede elegir entre estas opciones.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Orden {
    IdAsc,
    IdDesc,
    NombreAsc,
    NombreDesc,
    EdadAsc,
    EdadDesc,
}

impl Orden {
    pub const TODOS: [Orden; 6] = [
        Orden::IdAsc,
        Orden::IdDesc,
        Orden::NombreAsc,
        Orden::NombreDesc,
        Orden::EdadAsc,
        Orden::EdadDesc,
    ];

    /// Fragmento SQL fijo. Siempre desempatamos por `id` para que las páginas
    /// sean estables (si dos usuarios tienen la misma edad, el orden no cambia
    /// de una consulta a otra y ninguno se repite o se salta entre páginas).
    fn sql(self) -> &'static str {
        match self {
            Orden::IdAsc => "id ASC",
            Orden::IdDesc => "id DESC",
            Orden::NombreAsc => "nombre COLLATE NOCASE ASC, id ASC",
            Orden::NombreDesc => "nombre COLLATE NOCASE DESC, id ASC",
            Orden::EdadAsc => "edad ASC, id ASC",
            Orden::EdadDesc => "edad DESC, id ASC",
        }
    }
}

/// Cómo se ve cada orden en el menú de `inquire`.
impl fmt::Display for Orden {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let texto = match self {
            Orden::IdAsc => "Id (menor a mayor)",
            Orden::IdDesc => "Id (mayor a menor)",
            Orden::NombreAsc => "Nombre (A-Z)",
            Orden::NombreDesc => "Nombre (Z-A)",
            Orden::EdadAsc => "Edad (menor a mayor)",
            Orden::EdadDesc => "Edad (mayor a menor)",
        };
        write!(f, "{texto}")
    }
}

/// Etiquetas de los rangos de edad, en el mismo orden que el `CASE` del SQL.
pub const RANGOS_EDAD: [&str; 5] = ["0–17", "18–29", "30–44", "45–59", "60+"];

/// Resumen de los datos. Si no hay usuarios, los `Option` son `None`.
#[derive(Debug, PartialEq)]
pub struct Estadisticas {
    pub total: u32,
    pub edad_promedio: Option<f64>,
    pub mas_joven: Option<Usuario>,
    pub mayor: Option<Usuario>,
    /// Cuántos usuarios hay en cada rango de `RANGOS_EDAD` (siempre 5 valores).
    pub por_rango: [u32; 5],
}

/// Prepara lo que escribió el usuario para usarlo en un `LIKE`.
///
/// En `LIKE`, `%` significa "cualquier texto" y `_` "cualquier letra". Si el
/// usuario busca "50%" no queremos que `%` actúe como comodín, así que le
/// ponemos `\` delante (y le decimos a SQLite que `\` es el escape).
/// Al final rodeamos todo con `%...%` para buscar "que contenga".
fn patron_like(texto: &str) -> String {
    let mut patron = String::from("%");
    for c in texto.chars() {
        if matches!(c, '%' | '_' | '\\') {
            patron.push('\\');
        }
        patron.push(c);
    }
    patron.push('%');
    patron
}

/// Condición SQL de búsqueda: el nombre o el email contienen el patrón (?1).
/// `ESCAPE '\'` indica que la barra invertida escapa a `%` y `_`.
const FILTRO_TEXTO: &str = "(nombre LIKE ?1 ESCAPE '\\' OR email LIKE ?1 ESCAPE '\\')";

// ---------- Repositorio ----------

/// Guarda los usuarios en una base de datos SQLite.
///
/// La API pública (crear, listar, buscar, actualizar, eliminar) es casi la
/// misma que cuando guardábamos en JSON: es el patrón *Repository* de Spring.
/// El resto del programa no sabe (ni le importa) cómo se guardan los datos.
pub struct Repositorio {
    conn: Connection,
}

impl Repositorio {
    /// Abre (o crea) la base de datos en `ruta` y prepara la tabla.
    pub fn abrir(ruta: impl AsRef<Path>) -> Result<Self, ErrorRepo> {
        // `?` convierte rusqlite::Error en ErrorRepo gracias al `From` de arriba.
        Self::preparar(Connection::open(ruta)?)
    }

    /// Base de datos temporal en memoria (se pierde al cerrar). Útil en pruebas.
    #[cfg(test)]
    pub fn en_memoria() -> Result<Self, ErrorRepo> {
        Self::preparar(Connection::open_in_memory()?)
    }

    /// Crea la tabla si todavía no existe.
    fn preparar(conn: Connection) -> Result<Self, ErrorRepo> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS usuarios (
                id     INTEGER PRIMARY KEY AUTOINCREMENT,
                nombre TEXT NOT NULL,
                email  TEXT NOT NULL UNIQUE COLLATE NOCASE,
                edad   INTEGER NOT NULL
            )",
            [],
        )?;
        Ok(Self { conn })
    }

    /// Convierte una fila de la base de datos en un `Usuario`.
    fn desde_fila(fila: &Row) -> rusqlite::Result<Usuario> {
        Ok(Usuario {
            id: fila.get("id")?,
            nombre: fila.get("nombre")?,
            email: fila.get("email")?,
            edad: fila.get("edad")?,
        })
    }

    // ---------- CRUD ----------

    /// CREATE: agrega un usuario nuevo y devuelve su id.
    pub fn crear(&self, nombre: &str, email: &str, edad: u8) -> Result<u32, ErrorRepo> {
        // `?` en parámetros `?1, ?2...` = valores que SQLite sustituye de forma
        // segura (evita inyección SQL). RETURNING nos devuelve el id generado.
        let id = self.conn.query_row(
            "INSERT INTO usuarios (nombre, email, edad) VALUES (?1, ?2, ?3) RETURNING id",
            params![nombre, email, edad],
            |fila| fila.get(0),
        )?;
        Ok(id)
    }

    /// READ: todos los usuarios, ordenados por id.
    pub fn listar(&self) -> Result<Vec<Usuario>, ErrorRepo> {
        let mut consulta = self
            .conn
            .prepare("SELECT id, nombre, email, edad FROM usuarios ORDER BY id")?;
        let usuarios = consulta
            .query_map([], Self::desde_fila)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(usuarios)
    }

    /// READ: un usuario por id. `Option` = puede que exista o no.
    pub fn buscar(&self, id: u32) -> Result<Option<Usuario>, ErrorRepo> {
        let usuario = self
            .conn
            .query_row(
                "SELECT id, nombre, email, edad FROM usuarios WHERE id = ?1",
                params![id],
                Self::desde_fila,
            )
            // `.optional()` convierte "no hay filas" en Ok(None) en vez de error.
            .optional()?;
        Ok(usuario)
    }

    /// UPDATE: reemplaza los datos de un usuario existente.
    pub fn actualizar(&self, id: u32, nombre: &str, email: &str, edad: u8) -> Result<(), ErrorRepo> {
        let filas = self.conn.execute(
            "UPDATE usuarios SET nombre = ?1, email = ?2, edad = ?3 WHERE id = ?4",
            params![nombre, email, edad, id],
        )?;
        // Si no se tocó ninguna fila, ese id no existía.
        if filas == 0 {
            return Err(ErrorRepo::NoExiste(id));
        }
        Ok(())
    }

    /// DELETE: elimina un usuario y lo devuelve.
    pub fn eliminar(&self, id: u32) -> Result<Usuario, ErrorRepo> {
        let usuario = self.buscar(id)?.ok_or(ErrorRepo::NoExiste(id))?;
        self.conn
            .execute("DELETE FROM usuarios WHERE id = ?1", params![id])?;
        Ok(usuario)
    }

    // ---------- Paginación, búsqueda y estadísticas ----------

    /// Cuántos usuarios hay en total.
    pub fn contar(&self) -> Result<u32, ErrorRepo> {
        self.contar_texto("")
    }

    /// Cuántos usuarios contienen `texto` en el nombre o el email.
    /// Con texto vacío cuenta a todos (el patrón `%%` coincide con todo).
    pub fn contar_texto(&self, texto: &str) -> Result<u32, ErrorRepo> {
        let sql = format!("SELECT COUNT(*) FROM usuarios WHERE {FILTRO_TEXTO}");
        let total = self
            .conn
            .query_row(&sql, params![patron_like(texto)], |fila| fila.get(0))?;
        Ok(total)
    }

    /// Una página de usuarios. `numero` empieza en 1 (0 se trata como 1).
    pub fn pagina(&self, orden: Orden, numero: u32, por_pagina: u32) -> Result<Vec<Usuario>, ErrorRepo> {
        self.buscar_texto("", orden, numero, por_pagina)
    }

    /// Una página de los usuarios que contienen `texto` (sin distinguir
    /// mayúsculas) en el nombre o el email.
    pub fn buscar_texto(
        &self,
        texto: &str,
        orden: Orden,
        numero: u32,
        por_pagina: u32,
    ) -> Result<Vec<Usuario>, ErrorRepo> {
        // Página 1 -> OFFSET 0, página 2 -> OFFSET por_pagina, etc.
        let saltar = u64::from(numero.max(1) - 1) * u64::from(por_pagina);
        let saltar = i64::try_from(saltar).unwrap_or(i64::MAX);

        // `format!` solo mete texto nuestro (la condición fija y el ORDER BY
        // del enum). Lo que escribe el usuario va siempre en `?1`.
        let sql = format!(
            "SELECT id, nombre, email, edad FROM usuarios
             WHERE {FILTRO_TEXTO}
             ORDER BY {}
             LIMIT ?2 OFFSET ?3",
            orden.sql()
        );
        let mut consulta = self.conn.prepare(&sql)?;
        let usuarios = consulta
            .query_map(params![patron_like(texto), por_pagina, saltar], Self::desde_fila)?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(usuarios)
    }

    /// Estadísticas calculadas por SQLite con funciones de agregación.
    pub fn estadisticas(&self) -> Result<Estadisticas, ErrorRepo> {
        // COUNT cuenta filas y AVG promedia. Con la tabla vacía, AVG da NULL,
        // que en Rust llega como `None` (por eso es `Option<f64>`).
        let (total, edad_promedio): (u32, Option<f64>) = self.conn.query_row(
            "SELECT COUNT(*), AVG(edad) FROM usuarios",
            [],
            |fila| Ok((fila.get(0)?, fila.get(1)?)),
        )?;

        // MIN/MAX nos dan la edad; después buscamos a quien la tiene
        // (si hay empate, el de menor id).
        let mas_joven = self
            .conn
            .query_row(
                "SELECT id, nombre, email, edad FROM usuarios
                 WHERE edad = (SELECT MIN(edad) FROM usuarios) ORDER BY id LIMIT 1",
                [],
                Self::desde_fila,
            )
            .optional()?;
        let mayor = self
            .conn
            .query_row(
                "SELECT id, nombre, email, edad FROM usuarios
                 WHERE edad = (SELECT MAX(edad) FROM usuarios) ORDER BY id LIMIT 1",
                [],
                Self::desde_fila,
            )
            .optional()?;

        // CASE clasifica cada edad en un rango (0 a 4) y GROUP BY agrupa por
        // ese número para contar cuántos hay en cada uno.
        let mut consulta = self.conn.prepare(
            "SELECT CASE WHEN edad < 18 THEN 0
                         WHEN edad < 30 THEN 1
                         WHEN edad < 45 THEN 2
                         WHEN edad < 60 THEN 3
                         ELSE 4 END AS rango,
                    COUNT(*)
             FROM usuarios GROUP BY rango",
        )?;
        let mut por_rango = [0u32; 5];
        let filas = consulta.query_map([], |fila| Ok((fila.get::<_, u8>(0)?, fila.get::<_, u32>(1)?)))?;
        for fila in filas {
            let (rango, cantidad) = fila?;
            por_rango[usize::from(rango)] = cantidad; // los rangos sin usuarios se quedan en 0
        }

        Ok(Estadisticas { total, edad_promedio, mas_joven, mayor, por_rango })
    }
}

// Las pruebas se ejecutan con `cargo test`.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crear_asigna_ids_consecutivos() {
        let repo = Repositorio::en_memoria().unwrap();
        assert_eq!(repo.crear("Ana", "ana@mail.com", 30), Ok(1));
        assert_eq!(repo.crear("Luis", "luis@mail.com", 25), Ok(2));
        assert_eq!(repo.listar().unwrap().len(), 2);
    }

    #[test]
    fn no_permite_emails_repetidos() {
        let repo = Repositorio::en_memoria().unwrap();
        repo.crear("Ana", "ana@mail.com", 30).unwrap();
        // Mismo email con otras mayúsculas: también cuenta como repetido.
        assert_eq!(
            repo.crear("Otra", "ANA@mail.com", 40),
            Err(ErrorRepo::EmailRepetido)
        );
    }

    #[test]
    fn actualizar_y_eliminar() {
        let repo = Repositorio::en_memoria().unwrap();
        let id = repo.crear("Ana", "ana@mail.com", 30).unwrap();

        repo.actualizar(id, "Ana María", "ana@mail.com", 31).unwrap();
        let ana = repo.buscar(id).unwrap().unwrap();
        assert_eq!(ana.nombre, "Ana María");
        assert_eq!(ana.edad, 31);

        let eliminado = repo.eliminar(id).unwrap();
        assert_eq!(eliminado.id, id);
        assert!(repo.buscar(id).unwrap().is_none());
        assert_eq!(repo.eliminar(id), Err(ErrorRepo::NoExiste(id)));
    }

    #[test]
    fn actualizar_inexistente_o_con_email_de_otro_falla() {
        let repo = Repositorio::en_memoria().unwrap();
        assert_eq!(
            repo.actualizar(99, "X", "x@mail.com", 20),
            Err(ErrorRepo::NoExiste(99))
        );

        repo.crear("Ana", "ana@mail.com", 30).unwrap();
        let luis = repo.crear("Luis", "luis@mail.com", 25).unwrap();
        assert_eq!(
            repo.actualizar(luis, "Luis", "ana@mail.com", 25),
            Err(ErrorRepo::EmailRepetido)
        );
    }

    #[test]
    fn los_datos_persisten_en_el_archivo() {
        let ruta = std::env::temp_dir().join("crud_usuarios_test_persistencia.db");
        let _ = std::fs::remove_file(&ruta);

        let original = {
            let repo = Repositorio::abrir(&ruta).unwrap();
            repo.crear("Ana", "ana@mail.com", 30).unwrap();
            repo.listar().unwrap()
        }; // aquí `repo` sale de alcance y se cierra la conexión

        // Volvemos a abrir desde disco, como si reiniciáramos el programa.
        let recargado = Repositorio::abrir(&ruta).unwrap();
        assert_eq!(recargado.listar().unwrap(), original);

        drop(recargado);
        let _ = std::fs::remove_file(ruta);
    }

    // ---------- Paginación, búsqueda, orden y estadísticas ----------

    /// Repositorio en memoria con `n` usuarios: "Usuario 1" (edad 1) ... "Usuario n".
    fn repo_con(n: u8) -> Repositorio {
        let repo = Repositorio::en_memoria().unwrap();
        for i in 1..=n {
            repo.crear(&format!("Usuario {i}"), &format!("u{i}@mail.com"), i).unwrap();
        }
        repo
    }

    fn ids(usuarios: &[Usuario]) -> Vec<u32> {
        usuarios.iter().map(|u| u.id).collect()
    }

    #[test]
    fn paginacion_con_bordes() {
        let repo = repo_con(25);
        assert_eq!(repo.contar().unwrap(), 25);

        let p1 = repo.pagina(Orden::IdAsc, 1, 10).unwrap();
        assert_eq!(ids(&p1), (1..=10).collect::<Vec<_>>());
        let p2 = repo.pagina(Orden::IdAsc, 2, 10).unwrap();
        assert_eq!(ids(&p2), (11..=20).collect::<Vec<_>>());
        // Última página incompleta.
        let p3 = repo.pagina(Orden::IdAsc, 3, 10).unwrap();
        assert_eq!(ids(&p3), (21..=25).collect::<Vec<_>>());
        // Más allá del final: vacía, sin error.
        assert!(repo.pagina(Orden::IdAsc, 4, 10).unwrap().is_empty());
        // La página 0 se trata como la 1.
        assert_eq!(repo.pagina(Orden::IdAsc, 0, 10).unwrap(), p1);
    }

    #[test]
    fn paginacion_exacta_y_base_vacia() {
        // Justo 10 usuarios: una sola página llena y la siguiente vacía.
        let repo = repo_con(10);
        assert_eq!(repo.pagina(Orden::IdAsc, 1, 10).unwrap().len(), 10);
        assert!(repo.pagina(Orden::IdAsc, 2, 10).unwrap().is_empty());

        let vacio = Repositorio::en_memoria().unwrap();
        assert_eq!(vacio.contar().unwrap(), 0);
        assert!(vacio.pagina(Orden::IdAsc, 1, 10).unwrap().is_empty());
    }

    /// Repositorio con nombres y emails pensados para probar la búsqueda.
    fn repo_busqueda() -> Repositorio {
        let repo = Repositorio::en_memoria().unwrap();
        repo.crear("Ana López", "ana@correo.com", 30).unwrap(); // 1
        repo.crear("Descuento 50%", "oferta@tienda.com", 40).unwrap(); // 2
        repo.crear("a_b", "guion@bajo.com", 20).unwrap(); // 3
        repo.crear("Zoe", "ZOE@Correo.COM", 25).unwrap(); // 4
        repo.crear("Carlos", "carlos@otro.org", 50).unwrap(); // 5
        repo
    }

    fn buscar_ids(repo: &Repositorio, texto: &str) -> Vec<u32> {
        ids(&repo.buscar_texto(texto, Orden::IdAsc, 1, 10).unwrap())
    }

    #[test]
    fn busqueda_ignora_mayusculas_y_mira_nombre_y_email() {
        let repo = repo_busqueda();
        assert_eq!(buscar_ids(&repo, "ANA"), vec![1]); // por nombre, en mayúsculas
        assert_eq!(buscar_ids(&repo, "zoe"), vec![4]); // por email, en minúsculas
        assert_eq!(buscar_ids(&repo, "correo.com"), vec![1, 4]); // email de dos usuarios
        assert_eq!(buscar_ids(&repo, "CARLOS"), vec![5]);
        assert_eq!(repo.contar_texto("correo").unwrap(), 2);
    }

    #[test]
    fn busqueda_trata_porcentaje_y_guion_bajo_como_texto() {
        let repo = repo_busqueda();
        // Si `%` fuera comodín, "%" coincidiría con todos.
        assert_eq!(buscar_ids(&repo, "%"), vec![2]);
        assert_eq!(buscar_ids(&repo, "50%"), vec![2]);
        // Si `_` fuera comodín, "a_b" también encontraría "Ana"... y "_" a todos.
        assert_eq!(buscar_ids(&repo, "_"), vec![3]);
        assert_eq!(buscar_ids(&repo, "a_b"), vec![3]);
        // La barra invertida tampoco rompe nada.
        assert!(buscar_ids(&repo, "\\").is_empty());
    }

    #[test]
    fn busqueda_sin_resultados_y_texto_peligroso() {
        let repo = repo_busqueda();
        assert!(buscar_ids(&repo, "nadie").is_empty());
        assert_eq!(repo.contar_texto("nadie").unwrap(), 0);
        // Un intento de inyección SQL es solo texto que no coincide con nada.
        assert!(buscar_ids(&repo, "'; DROP TABLE usuarios; --").is_empty());
        assert_eq!(repo.contar().unwrap(), 5);
    }

    #[test]
    fn busqueda_tambien_se_pagina() {
        let repo = repo_con(25); // todos se llaman "Usuario N"
        assert_eq!(repo.contar_texto("usuario").unwrap(), 25);
        let p3 = repo.buscar_texto("usuario", Orden::IdAsc, 3, 10).unwrap();
        assert_eq!(ids(&p3), (21..=25).collect::<Vec<_>>());
        // "Usuario 1" encuentra 1, 10..19 -> 11 usuarios.
        assert_eq!(repo.contar_texto("usuario 1").unwrap(), 11);
    }

    #[test]
    fn cada_orden_ordena_como_se_espera() {
        let repo = Repositorio::en_memoria().unwrap();
        repo.crear("carla", "1@m.com", 40).unwrap(); // id 1
        repo.crear("Beto", "2@m.com", 20).unwrap(); // id 2
        repo.crear("Ana", "3@m.com", 40).unwrap(); // id 3
        repo.crear("Dora", "4@m.com", 30).unwrap(); // id 4

        let en_orden = |orden| ids(&repo.pagina(orden, 1, 10).unwrap());
        assert_eq!(en_orden(Orden::IdAsc), vec![1, 2, 3, 4]);
        assert_eq!(en_orden(Orden::IdDesc), vec![4, 3, 2, 1]);
        // Nombre sin distinguir mayúsculas: Ana, Beto, carla, Dora.
        assert_eq!(en_orden(Orden::NombreAsc), vec![3, 2, 1, 4]);
        assert_eq!(en_orden(Orden::NombreDesc), vec![4, 1, 2, 3]);
        // Edad; en empate (40 y 40) manda el id menor primero.
        assert_eq!(en_orden(Orden::EdadAsc), vec![2, 4, 1, 3]);
        assert_eq!(en_orden(Orden::EdadDesc), vec![1, 3, 4, 2]);
    }

    #[test]
    fn el_orden_tambien_aplica_a_la_busqueda() {
        let repo = repo_busqueda();
        let por_edad = repo
            .buscar_texto("correo", Orden::EdadDesc, 1, 10)
            .unwrap();
        assert_eq!(ids(&por_edad), vec![1, 4]); // Ana (30) antes que Zoe (25)
    }

    #[test]
    fn estadisticas_con_base_vacia() {
        let repo = Repositorio::en_memoria().unwrap();
        let e = repo.estadisticas().unwrap();
        assert_eq!(e.total, 0);
        assert_eq!(e.edad_promedio, None);
        assert_eq!(e.mas_joven, None);
        assert_eq!(e.mayor, None);
        assert_eq!(e.por_rango, [0; 5]);
    }

    #[test]
    fn estadisticas_con_datos() {
        let repo = Repositorio::en_memoria().unwrap();
        // Una edad en cada borde de rango: 17 | 18, 29 | 30, 44 | 45, 59 | 60.
        let edades = [10, 17, 18, 29, 30, 44, 45, 59, 60, 80];
        for (i, edad) in edades.iter().enumerate() {
            repo.crear(&format!("P{i}"), &format!("p{i}@m.com"), *edad).unwrap();
        }
        // Empate con el mayor: debe quedar el de menor id (P9, 80).
        repo.crear("Otro80", "otro@m.com", 80).unwrap();

        let e = repo.estadisticas().unwrap();
        assert_eq!(e.total, 11);
        // (10+17+18+29+30+44+45+59+60+80+80) / 11 = 472 / 11
        assert!((e.edad_promedio.unwrap() - 472.0 / 11.0).abs() < 1e-9);
        assert_eq!(e.mas_joven.unwrap().nombre, "P0");
        let mayor = e.mayor.unwrap();
        assert_eq!((mayor.nombre.as_str(), mayor.edad), ("P9", 80));
        assert_eq!(e.por_rango, [2, 2, 2, 2, 3]);
    }
}
