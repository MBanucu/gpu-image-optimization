use clap::Parser;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
pub struct Args {
    /// Scale factors (e.g. --scale 0.5 --scale 0.25)
    #[arg(short, long, num_args = 1.., value_delimiter = ' ', default_values_t = vec![0.5])]
    pub scale: Vec<f32>,

    /// Number of iterations
    #[arg(short, long, default_value_t = 1)]
    pub iterations: u32,

    /// Input JPEG files (e.g. --input a.jpg --input b.jpg)
    #[arg(short, long, num_args = 1.., value_delimiter = ' ', default_values_t = vec![String::from("input.jpg")])]
    pub input: Vec<String>,
}
