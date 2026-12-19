use helmdeck_proto::v1::*;
use prost::Message;

#[test]
fn frame_roundtrips() {
    let frame = TelemetryStreamResponse {
        vehicle: Some(VehicleFrame {
            state: Some(VehicleState {
                name: "Test Ship".into(),
                flight: Some(VehicleFlight {
                    state: Some(VehicleFlightState {
                        gear: Some(VehicleComponentDeploymentState::Deployed as i32),
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
                ..Default::default()
            }),
        }),
        ..Default::default()
    };
    let bytes = frame.encode_to_vec();
    let back = TelemetryStreamResponse::decode(bytes.as_slice()).unwrap();
    assert_eq!(back, frame);
    assert_eq!(back.vehicle.unwrap().state.unwrap().name, "Test Ship");
}
