//! Llena `usuarios.db` con 50 usuarios ficticios.
//!
//! Se ejecuta con:   cargo run --example sembrar
//!
//! Los archivos de `examples/` son programas aparte que viven en el mismo
//! proyecto. Como este proyecto es solo un binario (no una librería), traemos
//! los módulos con `#[path]`: es como "incluir" esos archivos aquí.

#[path = "../src/usuario.rs"]
mod usuario;

// Solo usamos `abrir`, `crear` y `listar`; el resto queda sin usar aquí y
// `allow(dead_code)` evita los avisos del compilador por eso.
#[allow(dead_code)]
#[path = "../src/repositorio.rs"]
mod repositorio;

use repositorio::{ErrorRepo, Repositorio};

const NOMBRES: [&str; 10] = [
    "Ana", "Luis", "María", "Carlos", "Sofía", "Jorge", "Valentina", "Diego", "Camila", "Andrés",
];

const APELLIDOS: [&str; 10] = [
    "García", "Rodríguez", "Martínez", "López", "González", "Pérez", "Sánchez", "Ramírez",
    "Torres", "Flores",
];

/// Quita tildes para que el email solo tenga letras simples.
fn sin_tildes(texto: &str) -> String {
    texto
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' => 'u',
            'ñ' => 'n',
            otro => otro,
        })
        .collect()
}

fn main() -> Result<(), ErrorRepo> {
    let repo = Repositorio::abrir("usuarios.db")?;

    let mut creados = 0;
    let mut repetidos = 0;

    for i in 0..50 {
        // Combinamos nombres y apellidos de forma variada (sin azar, así el
        // resultado es siempre el mismo).
        let nombre = NOMBRES[i % 10];
        let apellido = APELLIDOS[(i * 3 + i / 10) % 10];
        let nombre_completo = format!("{nombre} {apellido}");

        let email = format!(
            "{}.{}{}@ejemplo.com",
            sin_tildes(nombre).to_lowercase(),
            sin_tildes(apellido).to_lowercase(),
            i + 1
        );

        // Edades entre 18 y 77.
        let edad = 18 + ((i * 37) % 60) as u8;

        match repo.crear(&nombre_completo, &email, edad) {
            Ok(_) => creados += 1,
            // Si ya ejecutaste este programa antes, esos emails ya existen.
            Err(ErrorRepo::EmailRepetido) => repetidos += 1,
            Err(e) => return Err(e),
        }
    }

    println!("Usuarios creados: {creados}");
    if repetidos > 0 {
        println!("Omitidos porque ya existían: {repetidos}");
    }
    println!("Total en la base de datos: {}", repo.listar()?.len());
    Ok(())
}
