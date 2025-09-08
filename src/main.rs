use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use ringbuf::{HeapRb};
use std::error::Error;
use std::sync::{Arc, Mutex};
use biquad::{ Biquad, Coefficients, DirectForm1, ToHertz, Type};
use rand::{rngs::StdRng, Rng, SeedableRng};

fn main() -> Result<(), Box<dyn Error>> {
    let host = cpal::default_host();
    let input_device = host.default_input_device().expect("Nenhum mic detectado");
    let output_device = host.output_devices()?.find(|d| d.name().map(|name| name.contains("CABLE Input")).unwrap_or(false)).expect("Nenhuma saida de audio detectada.");

    println!("Usando Mic {}", input_device.name()?);
    println!("Usando Saida de Som {}", output_device.name()?);

    let input_config = input_device.default_input_config()?;
    let output_config = output_device.default_output_config()?;

    let ring_buffer = HeapRb::<f32>::new(4096);
    let (producer, consumer) = ring_buffer.split(); 

    let producer = Arc::new(Mutex::new(producer));
    let consumer = Arc::new(Mutex::new(consumer));
    let sample_rate = output_config.sample_rate().0 as f32;
    let consumer_out = Arc::clone(&consumer);


    let coeffs = Coefficients::<f32>::from_params(
        Type::BandPass,
        sample_rate.hz(),
        3000.0.hz(),
        2.5,
    ).unwrap();
    let mut filter = DirectForm1::<f32>::new(coeffs);
    let mut rng = StdRng::from_seed([0u8; 32]);

    let output_stream = output_device.build_output_stream(
        &output_config.config(),
        move |output_data: &mut [f32], _: &cpal::OutputCallbackInfo| {
            let mut consumer = consumer_out.lock().unwrap();
            for sample in output_data.iter_mut() {

                let input_sample = consumer.pop().unwrap_or(0.0);
                let filtered_sample = filter.run(input_sample);
                let distorted_sample = (filtered_sample * 1.5).clamp(-0.8, 0.8);

                let hiss = rng.random_range(-0.0005..0.0005);
                let crackle = if rng.random_bool(0.001) {
                    rng.random_range(-0.05..0.05)
                } else {
                    0.0
                };

                *sample = distorted_sample + hiss + crackle;
            }
        },
        |err| eprint!("um erro ocorreu na stream de saida: {}", err),
        None 
    )?;

    let input_stream = input_device.build_input_stream(
        &input_config.config(),
        move |input_data: &[f32], _: &cpal::InputCallbackInfo| {
            for &sample in input_data.iter() {
                let mut producer = producer.lock().unwrap();
                let _ = producer.push(sample);
            }
        },
        |err| eprintln!("Um erro ocorreu na stream de entrada: {}", err),
        None,
    )?;

    input_stream.play()?;
    output_stream.play()?;

    println!("Pressione Enter para sair...");
    std::thread::sleep(std::time::Duration::from_secs(600));

    Ok(())
}