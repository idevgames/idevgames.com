fn main() {
    topcoat::tailwind::BuildConfig::new()
        .input("src/styles.css")
        .render()
        .unwrap();
}
