use crate::prelude::*;


pub(crate) fn control_light(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut query: Query<&mut Transform, With<DirectionalLight>>,
    time: Res<Time>,
) {
    let mut transform = query.single_mut().unwrap();

    let speed = 1.5 * time.delta_secs();
    let height_speed = 5.0 * time.delta_secs();

    let mut pos = transform.translation;

    // Radius in XZ plane
    let radius = (pos.x * pos.x + pos.z * pos.z).sqrt();

    // Current angle
    let mut angle = pos.z.atan2(pos.x);

    // Left / Right → orbit
    if keyboard.pressed(KeyCode::ArrowLeft) {
        angle += speed;
    }
    if keyboard.pressed(KeyCode::ArrowRight) {
        angle -= speed;
    }

    // Up / Down → change height
    if keyboard.pressed(KeyCode::ArrowUp) {
        pos.y += height_speed;
    }
    if keyboard.pressed(KeyCode::ArrowDown) {
        pos.y -= height_speed;
    }

    // Recompute XZ from angle
    pos.x = radius * angle.cos();
    pos.z = radius * angle.sin();

    transform.translation = pos;

    // Always face center
    transform.look_at(Vec3::ZERO, Vec3::Y);

    // println!("transform.translation: {}, {}, {}", transform.translation.x, transform.translation.y, transform.translation.z);
}

pub(crate) fn rotate_camera(
    _time: Res<Time>,
    mut query: Query<&mut PanOrbitCamera>,
) {
    // 0.1 // very slow
    // 0.5 // smooth orbit
    // 1.0 // fast
    // 3.14 // half turn per second
    let _speed = 0.02; // radians per second

    for _camera in &mut query {
        // camera.target_yaw += speed * time.delta_secs();
    }
}

pub(crate) fn camera_system (
    _commands: Commands,
    _input: Res<ButtonInput<KeyCode>>,
    mut pan_orbit_camera_query: Query<(Entity, &mut Transform, &mut PanOrbitCamera)>,
) {
    for (_entity, _transform, _camera) in pan_orbit_camera_query.iter_mut() {
        // println!("{} {} {} {} {} {}", transform.translation.x, transform.translation.y, transform.translation.z, camera.pitch.unwrap_or(0.0), camera.yaw.unwrap_or(0.0), camera.radius.unwrap_or(0.0));

        // camera.target_focus = Vec3::new(-11.787005, -18.414095, -6.763353);
        // camera.target_pitch = 0.5195891;
        // camera.target_yaw = 3.5075233;

        // camera.target_focus = Vec3::new(-1.682478, -7.943027, 7.1121364);
        // camera.target_pitch = 0.42414474;
        // camera.target_yaw = 11.32574;

        // camera.target_focus = Vec3::new(0.0, 0.0, 0.0);
        // camera.target_pitch = 1.5707964;
        // camera.target_yaw = 3.3897135;

        // camera.target_focus = Vec3::new(0.0, 0.0, 0.0);
        // camera.target_pitch = 0.45261204;
        // camera.target_yaw = 5.672276;
        // camera.target_radius = 1389.1005;

        // camera.target_focus = Vec3::new(0.0, 0.0, 0.0);
        // camera.target_pitch = 0.5785724;
        // camera.target_yaw = 3.4044385;
        // camera.target_radius = 300.1057;

        // // // sydney park

        // // 1
        // transform.translation = Vec3::new( -197.68597 , 85.89532 , -149.87256 );
        // camera.target_pitch = 0.35853994;
        // camera.target_yaw = -2.7832546;
        // camera.target_radius = 226.4924;

        // // 2
        // transform.translation = Vec3::new( -479.72687 , 174.52373 , -181.89111 );
        // camera.target_pitch = 0.37703204;
        // camera.target_yaw = -2.1451187;
        // camera.target_radius = 456.6087;

        // // 3
        // transform.translation = Vec3::new( -301.97595 , 99.45987 , 650.8407 );
        // camera.target_pitch = 0.35648534;
        // camera.target_yaw = -0.024544075;
        // camera.target_radius = 403.97815;

        // // 4
        // transform.translation = Vec3::new( -201.47342 , 79.82013 , 633.57776 );
        // camera.target_pitch = 0.3379933;
        // camera.target_yaw = -0.5448704;
        // camera.target_radius = 428.8968;

        // // 5
        // transform.translation = Vec3::new( 404.58926 , 65.60274 , 185.15503 );
        // camera.target_pitch = 0.30306387;
        // camera.target_yaw = 1.8235958;
        // camera.target_radius = 428.8968;

        // // 6
        // transform.translation = Vec3::new( 298.1643 , 76.31409 , -87.73596 );
        // camera.target_pitch = 0.28457186;
        // camera.target_yaw = 2.4838228;
        // camera.target_radius = 494.0891;

        // // 7
        // transform.translation = Vec3::new( -49.98346 , 8.132753 , 99.09099 );
        // camera.target_pitch = 0.2003306;
        // camera.target_yaw = -0.33133972;
        // camera.target_radius = 74.21704;

        // // 8
        // transform.translation = Vec3::new( 366.04517 , 22.025494 , 261.154 );
        // camera.target_pitch = 0.22293073;
        // camera.target_yaw = 7.0538554;
        // camera.target_radius = 160.55333;

        // // 9
        // transform.translation = Vec3::new( 403.3779 , 8.608784 , 158.40166 );
        // camera.target_pitch = 0.17361858;
        // camera.target_yaw = 7.785252;
        // camera.target_radius = 147.96594;

        // // 10
        // transform.translation = Vec3::new( 43.75962 , 14.434605 , 547.8353 );
        // camera.target_pitch = 0.19622144;
        // camera.target_yaw = 6.3739834;
        // camera.target_radius = 282.5337;

        // // mausoleum charlottenburg

        // // 1
        // transform.translation = Vec3::new( 192.5791 , 57.065975 , 422.07993 );
        // camera.target_pitch = 0.29073593;
        // camera.target_yaw = 0.08590296;
        // camera.target_radius = 416.30655;

        // // 2
        // transform.translation = Vec3::new( 296.89655 , 112.40138 , -509.63287 );
        // camera.target_pitch = 0.36264956;
        // camera.target_yaw = 2.8519764;
        // camera.target_radius = 572.0366;

        // // solacz

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;

        // // 
        // transform.translation = Vec3::new(  ,  ,  );
        // camera.target_pitch = ;
        // camera.target_yaw = ;
        // camera.target_radius = ;
    }
}

//////////
// camera path
//////////

#[derive(Resource)]
pub(crate) struct CameraPath {
    pub(crate) points: Vec<(Vec3, f32, f32, f32)>,
    pub(crate) current_index: usize,
    pub(crate) segment_start_time: f32,
    pub(crate) segment_seconds: f32,
    pub(crate) active: bool,
}

pub(crate) fn load_camera_moves() -> Vec<(Vec3, f32, f32, f32)> {
    // A fresh checkout has no camera_path.txt (SPACE records waypoints into
    // it); treat a missing/unreadable file as an empty path instead of
    // panicking the whole app.
    let text = match fs::read_to_string("camera_path.txt") {
        Ok(text) => text,
        Err(e) => {
            println!("No camera path loaded ({e}): record waypoints with SPACE first; ENTER plays them back.");
            return Vec::new();
        }
    };

    text.lines()
        .filter_map(|line| {
            let nums: Vec<f32> = line
                .split_whitespace()
                .filter_map(|x| x.parse().ok())
                .collect();

            if nums.len() == 6 {
                Some((Vec3::new(nums[0], nums[1], nums[2]), nums[3], nums[4], nums[5]))
            } else {
                None
            }
        })
        .collect()
}

pub(crate) fn camera_record_move(
    keyboard: Res<ButtonInput<KeyCode>>,
    query: Query<(&Transform, &PanOrbitCamera)>,
) {
    let (transform, camera) = query.single().unwrap();
    
    if keyboard.just_pressed(KeyCode::Space) {
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open("camera_path.txt")
            .unwrap();

        let line = format!(
            "{} {} {} {} {} {}\n",
            transform.translation.x,
            transform.translation.y,
            transform.translation.z,
            camera.pitch.unwrap_or(0.0),
            camera.yaw.unwrap_or(0.0),
            camera.radius.unwrap_or(0.0)
        );

        file.write_all(line.as_bytes()).unwrap();

        println!("Recorded move: {}", line.trim());
    }
}

pub(crate) fn start_move_camera(
    time: Res<Time>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut path: ResMut<CameraPath>,
) {
    // Load lazily on ENTER only — reading the file every frame made a missing
    // camera_path.txt fatal at startup and hit the filesystem per frame.
    if keyboard.just_pressed(KeyCode::Enter) {
        let points = load_camera_moves();
        path.points = points;
        path.active = true;
        path.current_index = 0;
        path.segment_start_time = time.elapsed_secs()
    }
}

pub(crate) fn move_camera(
    time: Res<Time>,
    mut path: ResMut<CameraPath>,
    mut query: Query<(&mut Transform, &mut PanOrbitCamera)>,
) {
    if !path.active || path.points.len() < 2 {
        return;
    }

    let (mut transform, mut camera) = query.single_mut().unwrap();

    let from = path.points[path.current_index];
    let to = path.points[path.current_index + 1];

    let elapsed = time.elapsed_secs() - path.segment_start_time;
    let t = elapsed / path.segment_seconds;

    if t >= 1.0 {
        path.current_index += 1;
        path.segment_start_time = time.elapsed_secs();

        if path.current_index >= path.points.len() - 1 {
            path.active = false;
            return;
        }
    } else {
        if true {
            transform.translation = from.0.lerp(to.0, t);
        } else {
            camera.target_pitch = from.1 + (to.1 - from.1) * t;
            camera.target_yaw = from.2 + (to.2 - from.2) * t;
            camera.target_radius = from.3 + (to.3 - from.3) * t;
        }
    }
}
