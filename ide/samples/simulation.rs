// Energy in joules, with mass in kg and speed in m/s.
fn kinetic_energy(mass: f64, speed: f64) -> f64 {
    0.5 * mass * speed.powi(2)
}

fn main() {
    let energy = kinetic_energy(2.0, 3.0);
    println!("Energy: {energy} J");
}
