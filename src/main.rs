// Declaramos los módulos: Rust busca src/usuario.rs y src/repositorio.rs
mod repositorio;
mod usuario;

use std::io::{self, Write};

use repositorio::Repositorio;

const ARCHIVO_DATOS: &str = "usuarios.json";

fn main() {
    let mut repo = match Repositorio::cargar(ARCHIVO_DATOS) {
        Ok(repo) => repo,
        Err(e) => {
            eprintln!("Error: {e}");
            std::process::exit(1);
        }
    };

    println!("=== CRUD de usuarios ===");

    loop {
        println!();
        println!("1. Crear usuario");
        println!("2. Listar usuarios");
        println!("3. Ver usuario");
        println!("4. Actualizar usuario");
        println!("5. Eliminar usuario");
        println!("6. Salir");

        let opcion = leer_linea("Elige una opción: ");
        println!();

        match opcion.as_str() {
            "1" => crear(&mut repo),
            "2" => listar(&repo),
            "3" => ver(&repo),
            "4" => actualizar(&mut repo),
            "5" => eliminar(&mut repo),
            "6" => {
                println!("¡Hasta luego!");
                break;
            }
            _ => println!("Opción no válida, intenta de nuevo."),
        }
    }
}

// ---------- Acciones del menú ----------

fn crear(repo: &mut Repositorio) {
    println!("--- Nuevo usuario ---");
    let nombre = leer_texto("Nombre: ");
    let email = leer_email("Email: ");
    let edad = leer_edad("Edad: ");

    match repo.crear(nombre, email, edad) {
        Ok(id) => println!("✔ Usuario creado con id {id}"),
        Err(e) => println!("✘ {e}"),
    }
}

fn listar(repo: &Repositorio) {
    let usuarios = repo.listar();
    if usuarios.is_empty() {
        println!("No hay usuarios registrados.");
        return;
    }

    imprimir_encabezado();
    for usuario in usuarios {
        println!("{usuario}");
    }
    println!("\nTotal: {}", usuarios.len());
}

fn ver(repo: &Repositorio) {
    let id = leer_id("Id del usuario: ");
    match repo.buscar(id) {
        Some(usuario) => {
            imprimir_encabezado();
            println!("{usuario}");
        }
        None => println!("✘ No existe un usuario con id {id}"),
    }
}

fn actualizar(repo: &mut Repositorio) {
    let id = leer_id("Id del usuario a actualizar: ");

    // Clonamos el usuario para poder leer sus datos mientras pedimos los nuevos.
    let Some(actual) = repo.buscar(id).cloned() else {
        println!("✘ No existe un usuario con id {id}");
        return;
    };

    println!("Deja vacío un campo y presiona Enter para mantener el valor actual.");

    let nombre = leer_linea(&format!("Nombre [{}]: ", actual.nombre));
    let nombre = if nombre.is_empty() { actual.nombre } else { nombre };

    let email = loop {
        let email = leer_linea(&format!("Email [{}]: ", actual.email));
        if email.is_empty() {
            break actual.email.clone();
        }
        if email_valido(&email) {
            break email;
        }
        println!("Email no válido, intenta de nuevo.");
    };

    let edad = loop {
        let edad = leer_linea(&format!("Edad [{}]: ", actual.edad));
        if edad.is_empty() {
            break actual.edad;
        }
        match edad.parse::<u8>() {
            Ok(edad) if edad <= 130 => break edad,
            _ => println!("Edad no válida (0 a 130), intenta de nuevo."),
        }
    };

    match repo.actualizar(id, nombre, email, edad) {
        Ok(()) => println!("✔ Usuario actualizado"),
        Err(e) => println!("✘ {e}"),
    }
}

fn eliminar(repo: &mut Repositorio) {
    let id = leer_id("Id del usuario a eliminar: ");

    let Some(usuario) = repo.buscar(id) else {
        println!("✘ No existe un usuario con id {id}");
        return;
    };

    let respuesta = leer_linea(&format!("¿Seguro que quieres eliminar a {}? (s/n): ", usuario.nombre));
    if !respuesta.eq_ignore_ascii_case("s") {
        println!("Cancelado.");
        return;
    }

    match repo.eliminar(id) {
        Ok(usuario) => println!("✔ Usuario {} eliminado", usuario.nombre),
        Err(e) => println!("✘ {e}"),
    }
}

fn imprimir_encabezado() {
    println!("{:>4} | {:<20} | {:<28} | {:>4}", "ID", "Nombre", "Email", "Edad");
    println!("{}", "-".repeat(66));
}

// ---------- Lectura de datos desde el teclado ----------

/// Muestra un mensaje y devuelve lo que escribió el usuario (sin espacios extra).
fn leer_linea(mensaje: &str) -> String {
    print!("{mensaje}");
    io::stdout().flush().expect("no se pudo escribir en la consola");

    let mut entrada = String::new();
    let bytes = io::stdin()
        .read_line(&mut entrada)
        .expect("no se pudo leer la consola");

    // 0 bytes = se cerró la entrada (por ejemplo Ctrl+Z en Windows): salimos.
    if bytes == 0 {
        println!();
        std::process::exit(0);
    }

    entrada.trim().to_string()
}

/// Pide un texto que no puede estar vacío.
fn leer_texto(mensaje: &str) -> String {
    loop {
        let texto = leer_linea(mensaje);
        if !texto.is_empty() {
            return texto;
        }
        println!("Este campo es obligatorio.");
    }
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

fn leer_email(mensaje: &str) -> String {
    loop {
        let email = leer_linea(mensaje);
        if email_valido(&email) {
            return email;
        }
        println!("Email no válido, intenta de nuevo.");
    }
}

fn leer_edad(mensaje: &str) -> u8 {
    loop {
        match leer_linea(mensaje).parse::<u8>() {
            Ok(edad) if edad <= 130 => return edad,
            _ => println!("Edad no válida (0 a 130), intenta de nuevo."),
        }
    }
}

fn leer_id(mensaje: &str) -> u32 {
    loop {
        match leer_linea(mensaje).parse::<u32>() {
            Ok(id) => return id,
            Err(_) => println!("Escribe un número válido."),
        }
    }
}
