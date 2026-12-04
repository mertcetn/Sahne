use wallpaper_compiler::animation::Spec;
use wallpaper_compiler::css;
use wallpaper_compiler::{Source, Viewport, compile, compile_animated, compile_groups};
use wallpaper_format::Package;
use wallpaper_scene::Color;
use wallpaper_scene::animation::{Iterations, Property as AnimProperty};

fn build_package(html: &str, css: &str) -> Package {
    let manifest = br#"{"formatVersion":1,"apiVersion":1,"id":"m5-contract","name":"M5 Contract","entry":"index.html","preferredFps":60,"permissions":[]}"#;
    Package::from_entries(vec![
        ("manifest.json".to_owned(), manifest.to_vec()),
        ("index.html".to_owned(), html.as_bytes().to_vec()),
        ("styles.css".to_owned(), css.as_bytes().to_vec()),
    ])
    .expect("valid package")
}

#[test]
fn percentage_sizing_selectors_borders_and_gradients_compile() {
    let html = r#"<link rel="stylesheet" href="styles.css"><div id="card" class="panel"></div>"#;
    let css = r#"
        div.panel, .unused {
            left: 10%;
            top: 20%;
            width: 50%;
            height: 25%;
            background-color: #112233;
            background-image: linear-gradient(45deg, #112233, #445566);
            border-width: 4px;
            border-color: #ffffff;
            border-radius: 12px;
        }
    "#;
    let package = build_package(html, css);
    let viewport = Viewport {
        width: 1000,
        height: 800,
        background: Color([0, 0, 0, 255]),
    };
    let compiled = compile(&package, viewport).expect("compile M5 features");
    let nodes = &compiled.scene().scene().nodes;
    // Border outer rect + inner fill rect.
    assert_eq!(nodes.len(), 2);
    assert_eq!(nodes[0].bounds.x, 100.0);
    assert_eq!(nodes[0].bounds.y, 160.0);
    assert_eq!(nodes[0].bounds.width, 500.0);
    assert_eq!(nodes[0].bounds.height, 200.0);
    assert_eq!(nodes[1].bounds.x, 104.0);
    assert_eq!(nodes[1].bounds.y, 164.0);
    assert_eq!(nodes[1].bounds.width, 492.0);
    assert_eq!(nodes[1].bounds.height, 192.0);

    let deco = compiled
        .decorations()
        .get(&nodes[0].id)
        .expect("box decoration recorded");
    assert_eq!(deco.border_radius, 12.0);
    assert_eq!(deco.border_width, 4.0);
    assert!(deco.gradient.is_some());
}

#[test]
fn flexbox_row_and_stretch_position_children_deterministically() {
    let html = r#"<link rel="stylesheet" href="styles.css"><div id="row"><div id="a" class="item"></div><div id="b" class="item"></div></div>"#;
    let css = r#"
        #row {
            width: 500px;
            height: 200px;
            display: flex;
            flex-direction: row;
            justify-content: space-between;
            align-items: stretch;
            gap: 20px;
        }
        div.item {
            width: 100px;
        }
    "#;
    let package = build_package(html, css);
    let viewport = Viewport {
        width: 1000,
        height: 800,
        background: Color([0, 0, 0, 255]),
    };
    let compiled = compile_groups(&package, viewport).expect("compile flex groups");
    let layers = &compiled.scene().scene().layers;
    let a_id = compiled.symbols()["a"];
    let b_id = compiled.symbols()["b"];
    let a_layer = layers.iter().find(|l| l.id == a_id).expect("a layer");
    let b_layer = layers.iter().find(|l| l.id == b_id).expect("b layer");

    assert_eq!(a_layer.bounds.x, 0.0);
    assert_eq!(a_layer.bounds.height, 200.0);
    assert_eq!(b_layer.bounds.x, 400.0);
    assert_eq!(b_layer.bounds.height, 200.0);
}

#[test]
fn keyframes_parse_and_compile_to_validated_animation() {
    let html = r#"<link rel="stylesheet" href="styles.css"><div id="box"></div>"#;
    let css = r#"
        #box {
            width: 120px;
            height: 120px;
            background-color: #224466;
            opacity: 1;
        }
        @keyframes pulse {
            from { opacity: 0.2; }
            50% { opacity: 1.0; }
            to { opacity: 0.2; }
        }
    "#;
    let keyframes = css::parse_keyframes(Source {
        path: &wallpaper_format::RelativePath::parse("styles.css").unwrap(),
        text: css,
    })
    .expect("parse keyframes");
    assert_eq!(keyframes.len(), 1);
    assert_eq!(keyframes[0].name, "pulse");

    let spec = Spec::from_keyframes(
        "box".to_owned(),
        AnimProperty::Opacity,
        &keyframes[0],
        1000,
        Iterations::Forever,
        false,
    )
    .expect("build animation spec");

    let package = build_package(html, css);
    let viewport = Viewport {
        width: 800,
        height: 600,
        background: Color([0, 0, 0, 255]),
    };
    let animated = compile_animated(&package, viewport, spec).expect("compile animated keyframes");
    assert_eq!(animated.animation().animation().tracks.len(), 1);
    assert_eq!(animated.animation().animation().tracks[0].keys.len(), 3);
}
