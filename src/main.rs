// Declaramos los módulos: Rust busca src/usuario.rs y src/repositorio.rs
mod repositorio;
mod usuario;

use std::fmt;

use comfy_table::presets::UTF8_FULL;
use comfy_table::{Attribute, Cell, CellAlignment, Color, Table};
use inquire::validator::Validation;
use inquire::{Confirm, CustomType, InquireError, Select, Text};
use owo_colors::OwoColorize;

use repositorio::{Orden, RANGOS_EDAD, Repositorio};
use usuario::Usuario;

const ARCHIVO_DATOS: &str = "usuarios.db";

/// Cuántos usuarios se muestran por página en el listado.
const POR_PAGINA: u32 = 10;

/// Las opciones del menú. Un `enum` nos asegura que no se nos olvide
/// manejar ninguna en el `match` de `main`.
#[derive(Clone, Copy)]
enum Opcion {
    Crear,
    Listar,
    Buscar,
    Ver,
    Actualizar,
    Eliminar,
    Estadisticas,
    Salir,
}

/// El texto que `inquire` muestra para cada opción del menú.
impl fmt::Display for Opcion {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let texto = match self {
            Opcion::Crear => "Crear usuario",
            Opcion::Listar => "Listar usuarios",
            Opcion::Buscar => "Buscar por nombre o email",
            Opcion::Ver => "Ver usuario",
            Opcion::Actualizar => "Actualizar usuario",
            Opcion::Eliminar => "Eliminar usuario",
            Opcion::Estadisticas => "Estadísticas",
            Opcion::Salir => "Salir",
        };
        write!(f, "{texto}")
    }
}

const OPCIONES: [Opcion; 8] = [
    Opcion::Crear,
    Opcion::Listar,
    Opcion::Buscar,
    Opcion::Ver,
    Opcion::Actualizar,
    Opcion::Eliminar,
    Opcion::Estadisticas,
    Opcion::Salir,
];

fn main() {
    let repo = match Repositorio::abrir(ARCHIVO_DATOS) {
        Ok(repo) => repo,
        Err(e) => {
            eprintln!("{}", format!("Error: {e}").red());
            std::process::exit(1);
        }
    };

    println!("{}", "=== CRUD de usuarios ===".bold().cyan());

    loop {
        println!();
        // Cada acción devuelve `Result<(), InquireError>`: el error aparece si
        // el usuario pulsa Esc o Ctrl+C mientras `inquire` espera una respuesta.
        let resultado = Select::new("¿Qué quieres hacer?", OPCIONES.to_vec())
            .prompt()
            .and_then(|opcion| match opcion {
                Opcion::Crear => crear(&repo),
                Opcion::Listar => listar(&repo),
                Opcion::Buscar => buscar(&repo),
                Opcion::Ver => ver(&repo),
                Opcion::Actualizar => actualizar(&repo),
                Opcion::Eliminar => eliminar(&repo),
                Opcion::Estadisticas => estadisticas(&repo),
                Opcion::Salir => Err(InquireError::OperationInterrupted),
            });

        match resultado {
            Ok(()) => {}
            // Esc dentro de una acción: avisamos y volvemos al menú.
            Err(InquireError::OperationCanceled) => {
                println!("{}", "Operación cancelada.".yellow());
            }
            // Ctrl+C (o la opción Salir): salimos de forma limpia.
            Err(InquireError::OperationInterrupted) => {
                println!("¡Hasta luego!");
                break;
            }
            Err(e) => {
                eprintln!("{}", format!("Error en la consola: {e}").red());
                std::process::exit(1);
            }
        }
    }
}

// ---------- Mensajes ----------

fn exito(mensaje: &str) {
    println!("{}", format!("✔ {mensaje}").green());
}

fn error(mensaje: impl fmt::Display) {
    println!("{}", format!("✘ {mensaje}").red());
}

fn titulo(texto: &str) {
    println!("{}", texto.bold().cyan());
}

// ---------- Acciones del menú ----------

fn crear(repo: &Repositorio) -> Result<(), InquireError> {
    titulo("--- Nuevo usuario ---");
    // El `?` al final de cada línea: si el usuario pulsa Esc/Ctrl+C,
    // salimos de la función devolviendo ese "error" hacia `main`.
    let nombre = pedir_nombre(None)?;
    let email = pedir_email(None)?;
    let edad = pedir_edad(None)?;

    match repo.crear(&nombre, &email, edad) {
        Ok(id) => exito(&format!("Usuario creado con id {id}")),
        Err(e) => error(e),
    }
    Ok(())
}

fn listar(repo: &Repositorio) -> Result<(), InquireError> {
    let orden = elegir_orden()?;
    mostrar_paginas(repo, "", orden)
}

fn buscar(repo: &Repositorio) -> Result<(), InquireError> {
    titulo("--- Buscar usuarios ---");
    let texto = Text::new("Texto a buscar (en nombre o email):")
        .with_validator(|texto: &str| {
            Ok(if texto.trim().is_empty() {
                Validation::Invalid("Escribe algo para buscar.".into())
            } else {
                Validation::Valid
            })
        })
        .prompt()?;
    let orden = elegir_orden()?;
    mostrar_paginas(repo, texto.trim(), orden)
}

/// Opciones para moverse entre páginas. Solo mostramos las que tienen sentido.
#[derive(Clone, Copy, PartialEq)]
enum Navegacion {
    Siguiente,
    Anterior,
    Volver,
}

impl fmt::Display for Navegacion {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let texto = match self {
            Navegacion::Siguiente => "Siguiente página",
            Navegacion::Anterior => "Página anterior",
            Navegacion::Volver => "Volver al menú",
        };
        write!(f, "{texto}")
    }
}

/// Muestra los usuarios de a `POR_PAGINA`. Con `texto` vacío lista a todos;
/// si no, solo los que lo contienen en el nombre o el email.
fn mostrar_paginas(repo: &Repositorio, texto: &str, orden: Orden) -> Result<(), InquireError> {
    // Sin texto usamos `contar`/`pagina`; con texto, las versiones de búsqueda.
    let buscando = !texto.is_empty();
    let total = match if buscando { repo.contar_texto(texto) } else { repo.contar() } {
        Ok(total) => total,
        Err(e) => {
            error(e);
            return Ok(());
        }
    };
    if total == 0 {
        if texto.is_empty() {
            println!("No hay usuarios registrados.");
        } else {
            println!("{}", format!("No se encontró ningún usuario con \"{texto}\".").yellow());
        }
        return Ok(());
    }

    // `div_ceil` divide redondeando hacia arriba: 51 usuarios / 10 = 6 páginas.
    let paginas = total.div_ceil(POR_PAGINA);
    let mut actual = 1;

    loop {
        let consulta = if buscando {
            repo.buscar_texto(texto, orden, actual, POR_PAGINA)
        } else {
            repo.pagina(orden, actual, POR_PAGINA)
        };
        let usuarios = match consulta {
            Ok(usuarios) => usuarios,
            Err(e) => {
                error(e);
                return Ok(());
            }
        };

        println!();
        titulo(&format!("Página {actual} de {paginas} · {total} usuarios"));
        imprimir_tabla(&usuarios);

        // Construimos solo las opciones que tienen sentido en esta página.
        let mut opciones = Vec::new();
        if actual < paginas {
            opciones.push(Navegacion::Siguiente);
        }
        if actual > 1 {
            opciones.push(Navegacion::Anterior);
        }
        opciones.push(Navegacion::Volver);

        match Select::new("Navegar:", opciones).prompt() {
            Ok(Navegacion::Siguiente) => actual += 1,
            Ok(Navegacion::Anterior) => actual -= 1,
            // Esc o "Volver al menú": regresamos al menú sin mensajes.
            Ok(Navegacion::Volver) | Err(InquireError::OperationCanceled) => return Ok(()),
            Err(e) => return Err(e),
        }
    }
}

fn elegir_orden() -> Result<Orden, InquireError> {
    Select::new("Ordenar por:", Orden::TODOS.to_vec()).prompt()
}

fn estadisticas(repo: &Repositorio) -> Result<(), InquireError> {
    let datos = match repo.estadisticas() {
        Ok(datos) => datos,
        Err(e) => {
            error(e);
            return Ok(());
        }
    };
    if datos.total == 0 {
        println!("No hay usuarios registrados: todavía no hay estadísticas.");
        return Ok(());
    }

    titulo("--- Estadísticas ---");

    let mut resumen = tabla_base(["Dato", "Valor"]);
    resumen.add_row(["Total de usuarios".to_string(), datos.total.to_string()]);
    if let Some(promedio) = datos.edad_promedio {
        resumen.add_row(["Edad promedio".to_string(), format!("{promedio:.1}")]);
    }
    if let Some(u) = &datos.mas_joven {
        resumen.add_row(["Más joven".to_string(), format!("{} ({} años)", u.nombre, u.edad)]);
    }
    if let Some(u) = &datos.mayor {
        resumen.add_row(["Mayor".to_string(), format!("{} ({} años)", u.nombre, u.edad)]);
    }
    println!("{resumen}");

    println!();
    titulo("Usuarios por rango de edad");
    let mut rangos = tabla_base(["Rango", "Usuarios"]);
    for (etiqueta, cantidad) in RANGOS_EDAD.iter().zip(datos.por_rango) {
        rangos.add_row([etiqueta.to_string(), cantidad.to_string()]);
    }
    if let Some(c) = rangos.column_mut(1) {
        c.set_cell_alignment(CellAlignment::Right);
    }
    println!("{rangos}");
    Ok(())
}

fn ver(repo: &Repositorio) -> Result<(), InquireError> {
    let Some(usuario) = elegir_usuario(repo, "¿Qué usuario quieres ver?")? else {
        return Ok(());
    };
    imprimir_tabla(&[usuario]);
    Ok(())
}

fn actualizar(repo: &Repositorio) -> Result<(), InquireError> {
    let Some(actual) = elegir_usuario(repo, "¿Qué usuario quieres actualizar?")? else {
        return Ok(());
    };

    println!("Se muestra el valor actual: edítalo o pulsa Enter para dejarlo igual.");
    let nombre = pedir_nombre(Some(&actual.nombre))?;
    let email = pedir_email(Some(&actual.email))?;
    let edad = pedir_edad(Some(actual.edad))?;

    match repo.actualizar(actual.id, &nombre, &email, edad) {
        Ok(()) => exito("Usuario actualizado"),
        Err(e) => error(e),
    }
    Ok(())
}

fn eliminar(repo: &Repositorio) -> Result<(), InquireError> {
    let Some(usuario) = elegir_usuario(repo, "¿Qué usuario quieres eliminar?")? else {
        return Ok(());
    };

    let seguro = Confirm::new(&format!("¿Seguro que quieres eliminar a {}?", usuario.nombre))
        .with_default(false)
        .with_parser(&|respuesta| match respuesta.trim().to_lowercase().as_str() {
            "s" | "si" | "sí" | "y" | "yes" => Ok(true),
            "n" | "no" => Ok(false),
            _ => Err(()),
        })
        .with_formatter(&|respuesta| if respuesta { "Sí" } else { "No" }.to_string())
        .with_error_message("Responde con s (sí) o n (no).")
        .with_default_value_formatter(&|d| if d { "S/n" } else { "s/N" }.to_string())
        .prompt()?;

    if !seguro {
        println!("Cancelado.");
        return Ok(());
    }

    match repo.eliminar(usuario.id) {
        Ok(eliminado) => exito(&format!("Usuario {} eliminado", eliminado.nombre)),
        Err(e) => error(e),
    }
    Ok(())
}

// ---------- Ayudas de interfaz ----------

/// Muestra una lista con flechas (se puede escribir para filtrar) y devuelve
/// el usuario elegido. Devuelve `Ok(None)` si no hay usuarios o falla la base.
fn elegir_usuario(repo: &Repositorio, pregunta: &str) -> Result<Option<Usuario>, InquireError> {
    let usuarios = match repo.listar() {
        Ok(usuarios) => usuarios,
        Err(e) => {
            error(e);
            return Ok(None);
        }
    };
    if usuarios.is_empty() {
        println!("No hay usuarios registrados.");
        return Ok(None);
    }

    Ok(Some(Select::new(pregunta, usuarios).prompt()?))
}

/// Crea una tabla con bordes redondeados y el encabezado en negrita y cian.
fn tabla_base<const N: usize>(encabezado: [&str; N]) -> Table {
    let mut tabla = Table::new();
    tabla.load_style(UTF8_FULL.with_rounded_corners());
    tabla.set_header(encabezado.map(|t| Cell::new(t).add_attribute(Attribute::Bold).fg(Color::Cyan)));
    tabla
}

/// Dibuja los usuarios en una tabla con bordes redondeados.
fn imprimir_tabla(usuarios: &[Usuario]) {
    let mut tabla = tabla_base(["ID", "Nombre", "Email", "Edad"]);

    for u in usuarios {
        tabla.add_row([
            u.id.to_string(),
            u.nombre.clone(),
            u.email.clone(),
            u.edad.to_string(),
        ]);
    }

    // Los números se ven mejor alineados a la derecha.
    for columna in [0, 3] {
        if let Some(c) = tabla.column_mut(columna) {
            c.set_cell_alignment(CellAlignment::Right);
        }
    }

    println!("{tabla}");
}

// ---------- Campos con validación ----------

/// Pide el nombre (obligatorio). Si `actual` trae algo, aparece ya escrito.
fn pedir_nombre(actual: Option<&str>) -> Result<String, InquireError> {
    let mut pregunta = Text::new("Nombre:").with_validator(|texto: &str| {
        Ok(if texto.trim().is_empty() {
            Validation::Invalid("Este campo es obligatorio.".into())
        } else {
            Validation::Valid
        })
    });
    if let Some(valor) = actual {
        pregunta = pregunta.with_initial_value(valor);
    }
    Ok(pregunta.prompt()?.trim().to_string())
}

/// Pide el email y no deja avanzar hasta que tenga un formato válido.
fn pedir_email(actual: Option<&str>) -> Result<String, InquireError> {
    let mut pregunta = Text::new("Email:").with_validator(|texto: &str| {
        Ok(if email_valido(texto.trim()) {
            Validation::Valid
        } else {
            Validation::Invalid("Email no válido (ejemplo: ana@correo.com).".into())
        })
    });
    if let Some(valor) = actual {
        pregunta = pregunta.with_initial_value(valor);
    }
    Ok(pregunta.prompt()?.trim().to_string())
}

/// Pide la edad (0 a 130). `CustomType<u8>` convierte el texto a número por nosotros.
fn pedir_edad(actual: Option<u8>) -> Result<u8, InquireError> {
    let mut pregunta = CustomType::<u8>::new("Edad:")
        .with_error_message("Escribe un número entero entre 0 y 130.")
        .with_validator(|edad: &u8| {
            Ok(if *edad <= 130 {
                Validation::Valid
            } else {
                Validation::Invalid("La edad debe estar entre 0 y 130.".into())
            })
        });
    if let Some(valor) = actual {
        pregunta = pregunta.with_default(valor);
    }
    pregunta.prompt()
}

fn email_valido(email: &str) -> bool {
    // Validación sencilla: algo@algo.algo
    match email.split_once('@') {
        Some((usuario, dominio)) => {
            !usuario.is_empty() && dominio.contains('.') && !dominio.starts_with('.') && !dominio.ends_with('.')
        }
        None => false,
    }
}
