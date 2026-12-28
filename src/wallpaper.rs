use std::process::Command;
use gtk::prelude::*;
use gtk::{Application, ApplicationWindow, ContentFit, Picture};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};

pub fn init(app: &Application) {
    let bg_win = ApplicationWindow::builder()
        .application(app)
        .build();

    bg_win.init_layer_shell();
    bg_win.set_layer(Layer::Background);
    bg_win.set_keyboard_mode(KeyboardMode::None);

    for edge in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
        bg_win.set_anchor(edge, true);
    }

    let picture = Picture::for_filename("resources/orb.jpg");
    picture.set_content_fit(ContentFit::Cover);


    // 2. Create a GestureClick listening specifically for right-click (button 3)
    let gesture = gtk::GestureClick::builder()
        .button(3)
        .build();

    // 3. Run your command/code on right-click
    gesture.connect_pressed(|gesture, _n_press, x, y| {
        // Claim the event so parent widgets don't also handle it
        gesture.set_state(gtk::EventSequenceState::Claimed);

        println!("Right-clicked image at ({x}, {y})");

        // Example: spawn an external command without blocking the UI thread
        let _ = Command::new("foot").spawn();
    });

    // 4. Attach the controller to the picture
    picture.add_controller(gesture);

    bg_win.set_child(Some(&picture));
    bg_win.present();

}
