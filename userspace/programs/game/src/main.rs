#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use core::ptr;
use core::slice;
use core::time::Duration;

use ghostos_syscall::input::{KeyCode, MouseButton};

use game::input::{ButtonState, Input};
use game::math::Vec2;
use game::memory::MemoryArena;
use game::{self, Framebuffer, State, println};

const FRAME_TIME: f64 = 1.0 / 30.0;

const HEAP_ADDR: usize = 0x0000_0001_0000_0000;

const FRAMEBUFFER_WIDTH: usize = 1280;
const FRAMEBUFFER_HEIGHT: usize = 720;
const FRAMEBUFFER_BPP: usize = 3;
const FRAMEBUFFER_BYTE_LEN: usize = FRAMEBUFFER_WIDTH * FRAMEBUFFER_HEIGHT * FRAMEBUFFER_BPP;

const BACKBUFFER_SIZE: usize = FRAMEBUFFER_WIDTH * FRAMEBUFFER_HEIGHT;

static mut BUFFER: [u32; BACKBUFFER_SIZE] = [0; BACKBUFFER_SIZE];

#[unsafe(no_mangle)]
unsafe extern "C" fn _start(framebuffer: *mut u8, heap: *mut u8, heap_size: usize) -> ! {
    game::logger::init(ghostos_syscall::debug::print);

    let state_size = size_of::<State>();
    let arena_size = heap_size
        .checked_sub(state_size)
        .expect("heap too small for game state");

    let game_state = heap.cast::<State>();

    assert!(game_state.is_aligned());

    unsafe {
        ptr::write(game_state, State::default());
    }

    let game_state = unsafe { &mut *game_state };

    let arena_memory = unsafe {
        slice::from_raw_parts_mut(heap.add(state_size).cast::<MaybeUninit<u8>>(), arena_size)
    };

    let arena = MemoryArena::new(arena_memory);

    println!("Arena capacity: {} bytes", arena.remaining());

    let mut input = Input::default();

    game::profiling::calibrate(ghostos_syscall::time_now, |deadline| {
        ghostos_syscall::sleep_until(deadline);
    });

    let mut deadline = ghostos_syscall::time_now();
    let frame_time = Duration::from_secs_f64(FRAME_TIME);

    loop {
        #[allow(static_mut_refs)]
        let game_buffer = Framebuffer::new(FRAMEBUFFER_WIDTH, FRAMEBUFFER_HEIGHT, unsafe {
            &mut BUFFER
        });

        update_input(&mut input, FRAME_TIME as f32);

        game::update_and_render(game_state, &arena, game_buffer, &input);

        deadline += frame_time;
        if !ghostos_syscall::sleep_until(deadline) {
            #[cfg(debug_assertions)]
            println!("Game: FPS drop");
        }

        // TODO: Volatile?
        #[allow(static_mut_refs)]
        unsafe {
            for (index, pixel) in BUFFER.iter().enumerate() {
                let bytes = pixel.to_le_bytes();

                ptr::copy_nonoverlapping(
                    bytes.as_ptr(),
                    framebuffer.add(index * FRAMEBUFFER_BPP),
                    FRAMEBUFFER_BPP,
                );
            }
        }
    }
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    ghostos_syscall::debug::print(format_args!("{}\n", info));

    loop {
        core::hint::spin_loop();
    }
}

fn update_input(input: &mut Input, dt: f32) {
    let snapshot = ghostos_syscall::input_state();
    let keyboard = snapshot.keyboard();
    let mouse = snapshot.mouse();

    input.dt = dt;

    let controller = &mut input.controller;

    for (button, key) in [
        (&mut controller.w, KeyCode::W),
        (&mut controller.a, KeyCode::A),
        (&mut controller.s, KeyCode::S),
        (&mut controller.d, KeyCode::D),
        (&mut controller.q, KeyCode::Q),
        (&mut controller.e, KeyCode::E),
        (&mut controller.arrow_up, KeyCode::ArrowUp),
        (&mut controller.arrow_left, KeyCode::ArrowLeft),
        (&mut controller.arrow_down, KeyCode::ArrowDown),
        (&mut controller.arrow_right, KeyCode::ArrowRight),
        (&mut controller.enter, KeyCode::Return),
        (&mut controller.escape, KeyCode::Escape),
    ] {
        update_button(button, keyboard.is_down(key));
    }

    input.mouse.position = Vec2::new(mouse.x() as f32, mouse.y() as f32);

    update_button(&mut input.mouse.left, mouse.is_down(MouseButton::Left));
    update_button(&mut input.mouse.right, mouse.is_down(MouseButton::Right));
}

fn update_button(button: &mut ButtonState, down: bool) {
    button.half_transition_count = u32::from(button.ended_down != down);
    button.ended_down = down;
}
