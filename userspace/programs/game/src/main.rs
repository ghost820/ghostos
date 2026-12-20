#![no_std]
#![no_main]

use core::mem::MaybeUninit;
use core::panic::PanicInfo;
use core::ptr;
use core::slice;
use core::time::Duration;

use game::memory::MemoryArena;
use game::{self, Framebuffer, State, println};

const FRAME_TIME: f64 = 1.0 / 30.0;

const HEAP_ADDR: usize = 0x0000_0001_0000_0000;

const FRAMEBUFFER_WIDTH: usize = 1280;
const FRAMEBUFFER_HEIGHT: usize = 720;
const FRAMEBUFFER_BPP: usize = 3;
const FRAMEBUFFER_BYTE_LEN: usize = FRAMEBUFFER_WIDTH * FRAMEBUFFER_HEIGHT * FRAMEBUFFER_BPP;

static mut BUFFER: [u8; FRAMEBUFFER_BYTE_LEN] = [0u8; FRAMEBUFFER_BYTE_LEN];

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

    game::profiling::calibrate(ghostos_syscall::time_now, |deadline| {
        ghostos_syscall::sleep_until(deadline);
    });

    let mut deadline = ghostos_syscall::time_now();
    let frame_time = Duration::from_secs_f64(FRAME_TIME);

    loop {
        #[allow(static_mut_refs)]
        let game_buffer = Framebuffer::new(
            FRAMEBUFFER_WIDTH,
            FRAMEBUFFER_HEIGHT,
            FRAMEBUFFER_BPP,
            unsafe { &mut BUFFER },
        );

        game::update_and_render(game_state, &arena, game_buffer, FRAME_TIME as f32);

        deadline += frame_time;
        if !ghostos_syscall::sleep_until(deadline) {
            #[cfg(debug_assertions)]
            println!("Game: FPS drop");
        }

        // TODO: Volatile?
        #[allow(static_mut_refs)]
        unsafe {
            ptr::copy_nonoverlapping(BUFFER.as_ptr(), framebuffer, FRAMEBUFFER_BYTE_LEN);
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
