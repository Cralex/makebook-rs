; The makebook GB reader: the template GB books are built on.
;
; It reads the book format Makebook's GB reader reads (see "GB book ROMs" in
; docs/formats.md): text banks of sectors of lines, then a glyph bank. The
; builder copies this ROM and adds the book after it; the header fields at
; $0150-$015F say where things are.
;
; The screen is a bitmap: 360 tiles, each used once, so any pixel can be
; drawn. As the background can only reach 256 tiles at a time, the tile data
; area is switched at line 72 (a LYC interrupt) from $8000 to $8800/$9000.
; The top half's tiles are at $8000-$8B3F, the bottom half's at $8CC0-$97FF.
; Tiles are numbered down each column, so a column of pixels is a run of
; rows. Pages are drawn into a copy in WRAM laid out as tiles are, two bytes
; a row: the first (bitplane 0) for the top half of the screen, the second
; (bitplane 1) for the bottom half.
;
; On the original Game Boy the copy goes to one plane of the tiles while the
; LCD allows it: the screen is drawn into the plane not shown, which is then
; shown by changing the palette, so there are two screens there too. On a Game Boy Color the copy is used as it
; is: 180 tiles, each shown twice, in the top half with a palette that shows
; plane 0 and in the bottom half with one that shows plane 1. So there is
; room for two screens: the page is copied by DMA to the one not shown, which
; is then shown, and the tile data area need not be switched at line 72.

; ---- Hardware

DEF rP1    EQU $FF00
DEF rIF    EQU $FF0F
DEF rTMA   EQU $FF06
DEF rTAC   EQU $FF07
DEF rLCDC  EQU $FF40
DEF rSTAT  EQU $FF41
DEF rLY    EQU $FF44
DEF rLYC   EQU $FF45
DEF rBGP   EQU $FF47
DEF rKEY1  EQU $FF4D
DEF rVBK   EQU $FF4F
DEF rHDMA1 EQU $FF51
DEF rHDMA2 EQU $FF52
DEF rHDMA3 EQU $FF53
DEF rHDMA4 EQU $FF54
DEF rHDMA5 EQU $FF55
DEF rBCPS  EQU $FF68
DEF rBCPD  EQU $FF69
DEF rIE    EQU $FFFF

; MBC5
DEF RAM_ENABLE EQU $0000
DEF ROM_BANK_LO EQU $2000
DEF ROM_BANK_HI EQU $3000
DEF RAM_BANK EQU $4000
DEF SAVE_RAM EQU $A000

; Buttons, as read by ReadKeys
DEF KEY_A      EQU 0
DEF KEY_B      EQU 1
DEF KEY_SELECT EQU 2
DEF KEY_START  EQU 3
DEF KEY_RIGHT  EQU 4
DEF KEY_LEFT   EQU 5
DEF KEY_UP     EQU 6
DEF KEY_DOWN   EQU 7

; ---- The screen

DEF LCDC_TOP EQU $91        ; LCD on, tiles at $8000, map $9800, BG on
DEF LCDC_LOW EQU $81        ; the same, tiles at $8800/$9000
DEF LCDC_SECOND EQU $89     ; GBC: tiles at $8800/$9000, map $9C00
DEF SCREEN_W EQU 160
DEF TEXT_LEFT EQU 1           ; text lines start at x = 1
DEF SCREEN_H EQU 144
DEF SPLIT_Y EQU 72          ; first line of the bottom half
DEF COLUMNS EQU 20
DEF COL_BYTES EQU 2 * SPLIT_Y ; a column of the copy (both halves)
DEF BUFFER_LEN EQU COLUMNS * COL_BYTES
DEF VRAM_TOP EQU $8000
DEF VRAM_LOW EQU $8CC0      ; signed tile -52
DEF LOW_TILE_BIAS EQU 52
DEF SCREEN_TILES EQU COLUMNS * 9 ; the tiles of a half
DEF VRAM_SECOND EQU VRAM_TOP + 16 * SCREEN_TILES ; GBC: the second screen
DEF GLYPHS EQU $160         ; glyph numbers: $00-$5F, $60 + $00-$FF

; ---- The book (header fields the builder writes)

DEF H_FONT_HEIGHT EQU $0151
DEF H_LINE_HEIGHT EQU $0152
DEF H_TEXT_BANK EQU $0153
DEF H_GLYPH_BANK EQU $0155
DEF H_LINES EQU $015C
DEF H_CHECKSUM EQU $014E
DEF H_INDEX EQU $0170         ; ours: the index line (`~i`) + 1, or 0
DEF H_SPLASH_BANK EQU $0174   ; ours: the first splash screen's bank
DEF H_SPLASH_COUNT EQU $0176  ; ... and how many
DEF H_LINK_BANK EQU $0178     ; ours: the link table's first bank
DEF H_LINK_COUNT EQU $017A    ; ... and how many links
DEF H_PICTURE_BANK EQU $017C  ; ours: the pictures' directory bank
DEF H_PICTURE_COUNT EQU $017E ; ... and how many pictures
DEF H_LABELS EQU $0180        ; ours: the scroll bar's labels, or 0
DEF SPLASH_LEN EQU 16 + 2 * SCREEN_TILES * 16 ; frames, then the tiles

DEF RECORD_LEN EQU 14       ; a sector record
DEF REC_OFFSET EQU 2
DEF REC_LINES EQU 6
DEF REC_FLAGS EQU 9         ; high byte of the chapter field
DEF REC_FIRST EQU 10
DEF FLAG_CHAPTER EQU $80
DEF FLAG_VOLUME EQU $40

DEF SCREEN_COVER EQU 0
DEF SCREEN_TEXT EQU 1
DEF SCREEN_MARKS EQU 2        ; the bookmarks list (Start)
DEF SCREEN_SETTINGS EQU 3     ; Select
DEF SCREEN_SPLASH EQU 4       ; splash screen wSplash

DEF ROW_INDEX EQU 0           ; rows of the bookmarks list
DEF ROW_ADD EQU 1
DEF ROW_MARK EQU 2
DEF HISTORY_LEN EQU 8         ; places B goes back to
DEF SETTINGS_ROWS EQU 4

; Bookmarks are kept in the cartridge RAM, after the state: a count, then
; MAX_MARKS records of the line (4 bytes), its percent, and the start of
; its text (a length and up to MARK_SNIPPET bytes).
DEF MAX_MARKS EQU 20
DEF MARK_LEN EQU 32
DEF MARK_SNIPPET EQU MARK_LEN - 6
DEF SAVE_COUNT EQU SAVE_RAM + 16
DEF SAVE_MARKS EQU SAVE_RAM + 32

DEF MODE_LINE EQU 0
DEF MODE_PAGE EQU 1
DEF MODE_CHAPTER EQU 2
DEF MODE_VOLUME EQU 3

DEF STATE_LEN EQU 16
DEF READY_TRIED EQU 1       ; hReady: nothing prepared
DEF READY EQU 2             ; the screen not shown has wReadyTop's
DEF SAVE_DELAY EQU 90       ; frames after a change before it is saved
DEF REPEAT_DELAY EQU 18     ; frames before Up and Down repeat
DEF REPEAT_EVERY EQU 4
DEF QUEUE_LEN EQU 8         ; frames of presses waiting

; ---- Vectors and header

SECTION "vblank", ROM0[$0040]
    jp VBlank

SECTION "stat", ROM0[$0048]
    jp Stat

SECTION "timer", ROM0[$0050]
    jp Timer

SECTION "entry", ROM0[$0100]
    nop
    jp Start
    ds $0150 - @, 0         ; the cartridge header (rgbfix, the builder)
    ds 16, 0                ; the book's fields (the builder)
Marker:                     ; at $0160: tells the builder this is ours
    db "makebook-rs gb 3"
    ds 16, 0                ; fields of ours (the builder): H_INDEX
    ds $80, 0               ; H_LABELS: each a length and its bytes

; ---- Interrupts

SECTION "interrupts", ROM0

VBlank:
    push af
    ldh a, [hLCDC]
    ldh [rLCDC], a
    ldh a, [hBGP]
    ldh [rBGP], a
    ld a, 1
    ldh [hVBlank], a
    ; The keys, every frame even while a page is being drawn: each frame's
    ; presses go in a queue for the main loop (see TakeKey).
    push bc
    push hl
    ld hl, hTimer           ; a splash screen's time
    ld a, [hl+]
    or [hl]
    jr z, .timed
    dec hl
    ld a, [hl]
    sub 1
    ld [hl+], a
    ld a, [hl]
    sbc 0
    ld [hl-], a
    or [hl]
    jr nz, .timed
    ld a, 1
    ldh [hTimeUp], a
.timed:
    call QueueKeys
    pop hl
    pop bc
    pop af
    reti

; About 64 times a second: the keys, while the LCD is off (no vertical
; blanks), as when a splash screen loads.
Timer:
    push af
    ldh a, [rLCDC]
    bit 7, a
    jr nz, .on
    push bc
    push hl
    call QueueKeys
    pop hl
    pop bc
.on:
    pop af
    reti

; QueueKeys: read the keys and queue the presses (see TakeKey).
QueueKeys:
    call ReadKeys
    ld a, [wPressed]
    and a
    ret z
    ld b, a
    ldh a, [hQueuedKeys]
    or b
    ldh [hQueuedKeys], a
    ldh a, [hQueueIn]
    ld c, a
    inc a
    and QUEUE_LEN - 1
    ld l, a
    ldh a, [hQueueOut]
    cp l
    ret z                   ; full
    ld a, l
    ldh [hQueueIn], a
    ld a, c
    add LOW(hQueue)
    ld c, a
    ld a, b
    ldh [c], a
    ret

; At line 71: switch the tile data area in its HBlank, for line 72 on (on
; the original Game Boy only).
Stat:
    push af
.wait:
    ldh a, [rSTAT]
    and 3
    jr nz, .wait
    ld a, LCDC_LOW
    ldh [rLCDC], a
    pop af
    reti

; ---- Start

SECTION "main", ROM0

Start:
    di
    ld sp, $E000
    ld hl, $FF80            ; clear HRAM (keeping a)
    ld c, $7F
.hram:
    ld [hl], 0
    inc hl
    dec c
    jr nz, .hram
    cp $11                  ; A is $11 on a Game Boy Color
    ld a, 0
    jr nz, .dmg
    inc a
.dmg:
    ldh [hIsCGB], a

    ; Double speed on a Game Boy Color.
    and a
    jr z, .normal
    ld a, $30
    ldh [rP1], a
    xor a
    ldh [rIE], a
    ld a, 1
    ldh [rKEY1], a
    stop
.normal:

    ; LCD off, at a vertical blank.
.wait:
    ldh a, [rLY]
    cp SCREEN_H
    jr c, .wait
    xor a
    ldh [rLCDC], a

    ; Clear VRAM and WRAM.
    call ClearVram
    ld hl, $C000
    ld bc, $1F00
    xor a
    call Fill
    ld a, LCDC_TOP
    ldh [hLCDC], a

    call InitMap
    call LoadHeader
    call ScanGlyphs
    call ScanMarks
    ld a, $FF
    ld [wClip], a
    call LoadIndex
    call LoadState
    call Layout
    call ApplyScheme

    ; The splash screens, the cover, or straight to the text.
    ld a, [wSkipCover]
    and a
    ld a, SCREEN_TEXT
    jr nz, .screen
    ld a, [H_SPLASH_COUNT]
    and a
    ld a, SCREEN_COVER
    jr z, .screen
    ld a, SCREEN_SPLASH
.screen:
    ld [wScreen], a
    cp SCREEN_SPLASH
    jr nz, .render
    call LoadSplash
    jr .shown
.render:
    call Render
    call Present            ; the LCD is off: no waiting
.shown:

    ld a, SPLIT_Y - 1
    ldh [rLYC], a
    ld a, $40               ; LYC interrupt
    ldh [rSTAT], a
    ldh a, [hLCDC]
    ldh [rLCDC], a
    xor a
    ldh [rIF], a
    ; The timer: 4096 Hz (8192 at double speed), overflowing about 64
    ; times a second.
    ldh a, [hIsCGB]
    and a
    ld a, 256 - 64
    jr z, .tma
    ld a, 256 - 128
.tma:
    ldh [rTMA], a
    ld a, %100
    ldh [rTAC], a
    ldh a, [hIsCGB]
    and a
    ld a, %00000111         ; VBlank, STAT, timer
    jr z, .interrupts
    ld a, %00000101         ; VBlank, timer: no switch at line 72
.interrupts:
    ldh [rIE], a
    ei

MainLoop:
    call TakeKey
    jr nz, .key
    call WaitVBlank
    call TakeKey
.key:
    call HandleKeys
    call SplashTime
    ld a, [wDirty]
    and a
    jr z, .drawn
    cp 2
    jr z, .moved
    xor a
    ld [wDirty], a
    ld a, [wScreen]
    cp SCREEN_SPLASH
    jr nz, .notsplash
    call LoadSplash
    jr .drawn
.notsplash:
    ld a, [wSplashMode]     ; from the splash screens: the text's layout
    and a
    jr z, .text
    call LeaveSplash
    call Render
    call Present
    ldh a, [hLCDC]
    ldh [rLCDC], a
    jr .drawn
.text:
    call ShowReady
    jr c, .shown
    call ShowPrev
    jr c, .shown
    call Render
    ld a, [wScreen]
    cp SCREEN_MARKS
    jr c, .page
    call PresentList
    jr .shown
.page:
    call Present
.shown:
    xor a                   ; its previous screen is still to draw
    ldh [hPrevReady], a
.drawn:
    call MaybeSave
    call Prepare
    jr MainLoop
.moved:                     ; a list's highlight moved, nothing else
    xor a
    ld [wDirty], a
    call MoveHighlight
    call PresentList
    jr .drawn

; TakeKey: wTaken = the next presses from the queue, or 0 (and z).
TakeKey:
    di
    ldh a, [hQueueOut]
    ld b, a
    ldh a, [hQueueIn]
    cp b
    jr z, .none
    ld a, b
    add LOW(hQueue)
    ld c, a
    ldh a, [c]
    ld [wTaken], a
    ld a, b
    inc a
    and QUEUE_LEN - 1
    ldh [hQueueOut], a
    ld b, a
    ldh a, [hQueueIn]
    cp b
    jr nz, .more
    xor a                   ; none left
    ldh [hQueuedKeys], a
.more:
    ld a, [wTaken]
    and a
    ei
    ret
.none:
    xor a
    ld [wTaken], a
    ei
    ret

; Prepare: draw the screen Down would show (or the text's first, from the
; cover) ahead on the screen not shown, for ShowReady; then the one Up would
; show, in wPrevBuffer, for ShowPrev.
Prepare:
    ld a, [wScreen]         ; not for the lists
    cp SCREEN_MARKS
    ret nc
    ld a, [wCursor]         ; nor while choosing a link
    and a
    ret nz
    ldh a, [hQueuedKeys]    ; keys first
    and a
    ret nz
    ldh a, [hReady]
    and a
    jp nz, PreparePrev
    ld a, READY_TRIED
    ldh [hReady], a
    ld hl, wSavedTop
    ld de, wTop
    call Copy4
    ld a, [wScreen]
    ld [wSavedScreen], a
    cp SCREEN_TEXT
    jr z, .text
    ld a, SCREEN_TEXT       ; from the cover: the text where it opens (any
    ld [wScreen], a         ; key shows it: no stopping for keys)
    xor a
    ldh [hStopFor], a
    jr .draw
.text:
    ld a, ~(1 << KEY_DOWN)  ; stop for keys other than Down
    ldh [hStopFor], a
    ld a, 1
    ld [wDown], a
    call Step
    ld a, [wDirty]
    and a
    ret z                   ; at the end: nothing further
    xor a
    ld [wDirty], a
.draw:
    ld hl, wReadyTop
    ld de, wTop
    call Copy4
    ld a, [wMode]
    ld [wReadyMode], a
    ld a, [wBars]
    ld [wReadyBars], a
    ld a, 1
    ldh [hPreparing], a
    call Render
    xor a
    ldh [hPreparing], a
    ldh a, [hStopped]
    and a
    jr z, .drawn
    xor a                   ; stopped: try again later
    ldh [hStopped], a
    ldh [hReady], a
    jr .restore
.drawn:
    ld a, 1                 ; (the original Game Boy's copy stops for keys)
    ldh [hPreparing], a
    call CopyToHidden
    xor a
    ldh [hPreparing], a
    ldh a, [hStopped]
    and a
    jr z, .ready
    xor a
    ldh [hStopped], a
    ldh [hReady], a
    jr .restore
.ready:
    ld a, READY
    ldh [hReady], a
.restore:
    ld hl, wTop
    ld de, wSavedTop
    call Copy4
    ld a, [wSavedScreen]
    ld [wScreen], a
    ret

; ShowReady: carry if the screen to show is the one Prepare drew, now shown.
; Either way, that one is gone.
ShowReady:
    ldh a, [hReady]
    cp READY
    ld a, 0
    ldh [hReady], a
    jr nz, .no
    ld a, [wScreen]
    cp SCREEN_TEXT
    jr nz, .no
    ld a, [wCursor]
    and a
    jr nz, .no
    ld hl, wTop
    ld de, wReadyTop
    call Cmp32
    jr nz, .no
    ld a, [wMode]
    ld b, a
    ld a, [wReadyMode]
    cp b
    jr nz, .no
    ld a, [wBars]
    ld b, a
    ld a, [wReadyBars]
    cp b
    jr nz, .no
    call Flip
    scf
    ret
.no:
    and a
    ret

; PreparePrev: draw the screen Up would show in wPrevBuffer, if it is not
; there yet.
PreparePrev:
    ld a, [wScreen]
    cp SCREEN_TEXT
    ret nz
    ldh a, [hPrevReady]
    and a
    ret nz
    ld a, READY_TRIED
    ldh [hPrevReady], a
    ld hl, wSavedTop
    ld de, wTop
    call Copy4
    ld a, ~(1 << KEY_UP)    ; stop for keys other than Up
    ldh [hStopFor], a
    xor a
    ld [wDown], a
    call Step
    ld a, [wDirty]
    and a
    jr z, .restore          ; at the start: nothing before
    xor a
    ld [wDirty], a
    ld hl, wPrevTop
    ld de, wTop
    call Copy4
    ld a, [wMode]
    ld [wPrevMode], a
    ld a, [wBars]
    ld [wPrevBars], a
    ld a, 1
    ldh [hPreparing], a
    call Render
    xor a
    ldh [hPreparing], a
    ldh a, [hStopped]
    and a
    jr z, .drawn
    xor a                   ; stopped: try again later
    ldh [hStopped], a
    ldh [hPrevReady], a
    jr .restore
.drawn:
    call KeepBuffer
    ld a, READY
    ldh [hPrevReady], a
.restore:
    ld hl, wTop
    ld de, wSavedTop
    jp Copy4

; ShowPrev: carry if the screen to show is the one PreparePrev drew, now
; shown.
ShowPrev:
    ldh a, [hPrevReady]
    cp READY
    jr nz, .no
    ld a, [wScreen]
    cp SCREEN_TEXT
    jr nz, .no
    ld a, [wCursor]
    and a
    jr nz, .no
    ld hl, wTop
    ld de, wPrevTop
    call Cmp32
    jr nz, .no
    ld a, [wMode]
    ld b, a
    ld a, [wPrevMode]
    cp b
    jr nz, .no
    ld a, [wBars]
    ld b, a
    ld a, [wPrevBars]
    cp b
    jr nz, .no
    ld hl, wPrevBuffer
    call CopyHidden
    call Flip
    scf
    ret
.no:
    and a
    ret

; KeepBuffer: copy wBuffer to wPrevBuffer.
KeepBuffer:
    ld hl, wPrevBuffer
    ld de, wBuffer
    ld b, BUFFER_LEN / 16
.loop:
REPT 16
    ld a, [de]
    inc de
    ld [hl+], a
ENDR
    dec b
    jr nz, .loop
    ret

WaitVBlank:
    xor a
    ldh [hVBlank], a
.wait:
    halt
    ldh a, [hVBlank]
    and a
    jr z, .wait
    ret

; Fill: bc bytes (not 0) at hl with a.
Fill:
    ld d, a
.loop:
    ld a, d
    ld [hl+], a
    dec bc
    ld a, b
    or c
    jr nz, .loop
    ret

; Copy: bc bytes (not 0) from de to hl.
Copy:
    ld a, [de]
    ld [hl+], a
    inc de
    dec bc
    ld a, b
    or c
    jr nz, Copy
    ret

; The background map: tile (row, column) is column * 9 + row in the top
; half, column * 9 + row - 9 - 52 (signed) in the bottom half. On a Game Boy
; Color, column * 9 + row - 9 with palette 1 (plane 1), and a second map at
; $9C00 for the second screen, 180 tiles on.
InitMap:
    ldh a, [hIsCGB]
    and a
    jr nz, InitMapsCGB
    ld hl, $9800
    ld b, 0
.row:
    ld a, b
    cp 9
    jr c, .top
    sub 9 + LOW_TILE_BIAS
.top:
    ld e, a
    ld c, COLUMNS
.column:
    ld a, e
    ld [hl+], a
    add 9
    ld e, a
    dec c
    jr nz, .column
    ld de, 32 - COLUMNS
    add hl, de
    inc b
    ld a, b
    cp 18
    jr nz, .row
    ret

InitMapsCGB:
    ld hl, $9800
    ld c, 0
    call .map
    ld hl, $9C00
    ld c, SCREEN_TILES
    call .map
    ld a, 1
    ldh [rVBK], a
    ld hl, $9800 + 9 * 32
    ld bc, 9 * 32
    ld a, 1                 ; palette 1
    call Fill
    ld hl, $9C00 + 9 * 32
    ld bc, 9 * 32
    ld a, 1
    call Fill
    xor a
    ldh [rVBK], a
    ret
.map:
    ld b, 0
.row:
    ld a, b
    cp 9
    jr c, .top
    sub 9
.top:
    add c
    ld e, a
    ld d, COLUMNS
.column:
    ld a, e
    ld [hl+], a
    add 9
    ld e, a
    dec d
    jr nz, .column
    ld a, l
    add 32 - COLUMNS
    ld l, a
    adc h
    sub l
    ld h, a
    inc b
    ld a, b
    cp 18
    jr nz, .row
    ret

LoadHeader:
    ld a, [H_FONT_HEIGHT]
    cp 17
    jr c, .font
    ld a, 16
.font:
    ld [wFontHeight], a
    ld b, a
    ld a, [H_LINE_HEIGHT]
    and a
    jr nz, .line
    ld a, b
.line:
    cp 64
    jr c, .lineok
    ld a, 64
.lineok:
    ld [wLineHeight], a
    ld hl, wTextBank
    ld de, H_TEXT_BANK
    ld bc, 4                ; text bank, glyph bank
    call Copy
    ld hl, wTotal
    ld de, H_LINES
    ld bc, 4
    call Copy
    ret

; ---- Banks and the book's sectors

; SwitchBank: de = ROM bank for $4000-$7FFF.
SwitchBank:
    ld a, e
    ld [ROM_BANK_LO], a
    ld a, d
    ld [ROM_BANK_HI], a
    ret

SelectGlyphs:
    ld a, [wGlyphBank]
    ld e, a
    ld a, [wGlyphBank + 1]
    ld d, a
    jr SwitchBank

; RecFirst, RecNext: the book's sector records in turn. Return with the
; record's bank selected, hl at it and carry clear, or carry set at the end.
; The current record is kept in wRecBank, wRecPtr.
RecFirst:
    ld a, [wTextBank]
    ld [wRecBank], a
    ld a, [wTextBank + 1]
    ld [wRecBank + 1], a
    ld hl, $4000
    jr RecCheck

RecNext:
    ld a, [wRecPtr]
    ld l, a
    ld a, [wRecPtr + 1]
    ld h, a
    ld de, RECORD_LEN
    add hl, de
RecCheck:
    ld a, l
    ld [wRecPtr], a
    ld a, h
    ld [wRecPtr + 1], a
    ld a, [wRecBank]
    ld e, a
    ld a, [wRecBank + 1]
    ld d, a
    push hl
    call SwitchBank
    pop hl
    ld a, [hl+]
    ld b, a
    ld a, [hl-]
    ld c, a
    and b
    inc a
    jr z, .end              ; FF FF: the last bank's end
    ld a, b
    or c
    jr nz, .record
    ; 00 00: on to the next bank. Banks $20, $40 and $60 are empty.
.next:
    inc de
    ld a, d
    and a
    jr nz, .bank
    ld a, e
    cp $20
    jr z, .next
    cp $40
    jr z, .next
    cp $60
    jr z, .next
.bank:
    ld a, e
    ld [wRecBank], a
    ld a, d
    ld [wRecBank + 1], a
    ld hl, $4000
    jr RecCheck
.record:
    and a
    ret
.end:
    scf
    ret

; IterAtRecord: start reading lines at the record at hl (its bank
; selected, wRecBank/wRecPtr its place), skipping none.
IterAtRecord:
    ld a, [wRecBank]
    ld [wIterBank], a
    ld a, [wRecBank + 1]
    ld [wIterBank + 1], a
    ld a, [wRecPtr]
    ld [wIterRec], a
    ld a, [wRecPtr + 1]
    ld [wIterRec + 1], a
    push hl
    ld de, REC_OFFSET
    add hl, de
    ld a, [hl+]
    ld e, a
    ld a, [hl]
    add $40
    ld d, a                 ; de = $4000 + offset
    ld a, e
    ld [wIterPtr], a
    ld a, d
    ld [wIterPtr + 1], a
    pop hl
    ld de, REC_LINES
    add hl, de
    ld a, [hl]
    ld [wIterLeft], a
    ret

; Titles: 2 if the record at hl is sector 1 (which starts with the title
; rows, not counted in line numbers), else 0. Keeps hl.
Titles:
    ld a, [hl+]
    dec a
    ld b, a
    ld a, [hl-]
    or b
    ld a, 0
    ret nz
    ld a, 2
    ret

; FindBank: wRecBank = the last text bank whose first line is at most
; wTarget, found by halving (the text banks run from wTextBank to the glyph
; bank; an empty one, at a multiple of $20, stands for the bank after it).
FindBank:
    ld a, [wTextBank]
    ld [wLoBank], a
    ld a, [wTextBank + 1]
    ld [wLoBank + 1], a
    ld a, [wGlyphBank]
    sub 1
    ld [wHiBank], a
    ld a, [wGlyphBank + 1]
    sbc 0
    ld [wHiBank + 1], a
.loop:
    ld a, [wLoBank]
    ld c, a
    ld a, [wLoBank + 1]
    ld b, a
    ld a, [wHiBank]
    sub c
    ld l, a
    ld a, [wHiBank + 1]
    sbc b
    ld h, a
    jr c, .done
    or l
    jr z, .done
    inc hl                  ; mid = lo + (hi - lo + 1) / 2
    srl h
    rr l
    add hl, bc
    push hl
    ld d, h
    ld e, l
    call .probe
    pop hl
    jr c, .lower
    ld a, e                 ; lo = the bank probed
    ld [wLoBank], a
    ld a, d
    ld [wLoBank + 1], a
    jr .loop
.lower:
    dec hl                  ; hi = mid - 1
    ld a, l
    ld [wHiBank], a
    ld a, h
    ld [wHiBank + 1], a
    jr .loop
.done:
    ld a, [wLoBank]
    ld [wRecBank], a
    ld a, [wLoBank + 1]
    ld [wRecBank + 1], a
    ret
; .probe: carry unless bank de (or the one after, if de is empty) starts
; with a record whose first line is at most wTarget.
.probe:
    call SwitchBank
    ld hl, $4000
    ld a, [hl+]
    ld b, a
    ld c, [hl]
    or c
    jr nz, .record
    inc de
    ld a, [wHiBank]
    sub e
    ld a, [wHiBank + 1]
    sbc d
    ret c                   ; past hi
    call SwitchBank
    ld a, [hl-]
    ld c, a
    ld b, [hl]
    or b
    scf
    ret z
.record:
    ld a, b
    and c
    inc a
    scf
    ret z                   ; FF FF: no records
    push de
    ld hl, wTarget
    ld de, $4000 + REC_FIRST
    call Cmp32
    pop de
    ret

; SeekLine: set the line reader to line wTarget.
SeekLine:
    call FindBank
    ld hl, $4000
    call RecCheck
.loop:
    ret c
    call Titles
    ld [wTitles], a
    ld c, a
    push hl
    ld de, REC_FIRST
    add hl, de
    ld de, wFirst
    ld b, 4
.first:
    ld a, [hl+]
    ld [de], a
    inc de
    dec b
    jr nz, .first
    pop hl
    push hl
    ld de, REC_LINES
    add hl, de
    ld a, [hl]
    sub c                   ; lines in the record that have numbers
    ld hl, wEnd
    ld [hl+], a
    xor a
    ld [hl+], a
    ld [hl+], a
    ld [hl], a
    ld hl, wEnd
    ld de, wFirst
    call Add32              ; wEnd = first line after the record
    ld hl, wTarget
    ld de, wEnd
    call Cmp32
    pop hl
    jr c, .found
    call RecNext
    jr .loop
.found:
    call IterAtRecord
    ; Skip the title rows and the lines before the target.
    ld a, [wTarget]
    ld b, a
    ld a, [wFirst]
    ld c, a
    ld a, b
    sub c
    ld b, a
    ld a, [wTitles]
    add b
    and a
    ret z
    ld b, a
    ld a, [wIterPtr]
    ld l, a
    ld a, [wIterPtr + 1]
    ld h, a
.skip:
    ld a, [hl]
    inc a
    ld e, a
    ld d, 0
    jr nz, .short
    inc d                   ; a line of 255 bytes
.short:
    add hl, de
    ld a, [wIterLeft]
    dec a
    ld [wIterLeft], a
    dec b
    jr nz, .skip
    ld a, l
    ld [wIterPtr], a
    ld a, h
    ld [wIterPtr + 1], a
    ret

; NextLine: copy the next line to wLine (its length, then its bytes).
; Carry set if there is none.
NextLine:
    ld a, [wIterLeft]
    and a
    jr nz, .have
    ld a, [wIterBank]
    ld [wRecBank], a
    ld a, [wIterBank + 1]
    ld [wRecBank + 1], a
    ld a, [wIterRec]
    ld [wRecPtr], a
    ld a, [wIterRec + 1]
    ld [wRecPtr + 1], a
    call RecNext
    ret c
    call IterAtRecord
    jr NextLine
.have:
    dec a
    ld [wIterLeft], a
    ld a, [wIterBank]
    ld e, a
    ld a, [wIterBank + 1]
    ld d, a
    call SwitchBank
    ld a, [wIterPtr]
    ld e, a
    ld a, [wIterPtr + 1]
    ld d, a
    ld a, [de]
    ld c, a
    ld b, 0
    inc bc
    ld hl, wLine
    call Copy
    ld a, e
    ld [wIterPtr], a
    ld a, d
    ld [wIterPtr + 1], a
    and a
    ret

; ScanMarks: whether the book has chapters and volumes.
ScanMarks:
    xor a
    ld [wMarks], a
    call RecFirst
.loop:
    ret c
    ld de, REC_FLAGS
    add hl, de
    ld a, [wMarks]
    or [hl]
    and FLAG_CHAPTER | FLAG_VOLUME
    ld [wMarks], a
    call RecNext
    jr .loop

; FindMark: the line of the next (wDown set) or previous chapter or volume
; start (flag in wFlag) from the top line, into wTarget: the end of the
; book or 0 if there is none.
FindMark:
    ld a, [wDown]
    and a
    jr z, .up
    ld hl, wTarget
    ld de, wTotal
    call Copy4
    jr .scan
.up:
    ld hl, wTarget
    call Zero4
.scan:
    call RecFirst
.loop:
    ret c
    push hl
    ld de, REC_FLAGS
    add hl, de
    ld a, [wFlag]
    and [hl]
    jr z, .next
    inc hl                  ; the record's first line
    ld a, l
    ld [wTmp], a
    ld a, h
    ld [wTmp + 1], a
    ld d, h
    ld e, l
    ld a, [wDown]
    and a
    ld hl, wTop
    jr z, .before
    call Cmp32              ; carry: top < first
    jr nc, .next
    ; The first mark after the top line.
    ld a, [wTmp]
    ld e, a
    ld a, [wTmp + 1]
    ld d, a
    ld hl, wTarget
    call Copy4
    pop hl
    ret
.before:
    call Cmp32
    jr c, .done             ; marks from here are after the top line
    jr z, .done
    ld a, [wTmp]
    ld e, a
    ld a, [wTmp + 1]
    ld d, a
    ld hl, wTarget
    call Copy4
.next:
    pop hl
    call RecNext
    jr .loop
.done:
    pop hl
    ret

; ---- 32-bit numbers (little-endian, in memory)

; Add32: [hl] += [de].
Add32:
    ld b, 4
    and a
.loop:
    ld a, [de]
    adc [hl]
    ld [hl+], a
    inc de
    dec b
    jr nz, .loop
    ret

; Sub32: [hl] -= [de]; carry if it went below 0.
Sub32:
    ld b, 4
    and a
.loop:
    ld a, [de]
    ld c, a
    ld a, [hl]
    sbc c
    ld [hl+], a
    inc de
    dec b
    jr nz, .loop
    ret

; Cmp32: carry if [hl] < [de], zero if equal. Keeps hl, de.
Cmp32:
    push hl
    push de
    inc hl
    inc hl
    inc hl
    inc de
    inc de
    inc de
    ld b, 4
.loop:
    ld a, [de]
    ld c, a
    ld a, [hl]
    cp c
    jr nz, .done
    dec hl
    dec de
    dec b
    jr nz, .loop
.done:
    pop de
    pop hl
    ret

; Copy4: [hl] = [de].
Copy4:
    ld bc, 4
    jp Copy

Zero4:
    xor a
    ld [hl+], a
    ld [hl+], a
    ld [hl+], a
    ld [hl], a
    ret

; Byte32: [hl] = a.
Byte32:
    ld [hl+], a
    xor a
    ld [hl+], a
    ld [hl+], a
    ld [hl], a
    ret

; ---- Layout and moving

; Layout: the bar's height, lines on screen and the last top line, from the
; settings; the top line is kept within the book.
Layout:
    xor a
    ld b, a
    ld a, [wBars]
    and a
    jr z, .nobar
    ld a, [wLineHeight]
    cp 17
    jr c, .barh
    ld a, 16
.barh:
    add 2
    ld b, a
.nobar:
    ld a, b
    ld [wBarHeight], a
    ld a, SCREEN_H
    sub b
    ld b, a                 ; text area height
    ld a, [wLineHeight]
    ld c, a
    ld d, 0
.div:
    ld a, b
    sub c
    jr c, .divided
    ld b, a
    inc d
    jr .div
.divided:
    ld a, d
    and a
    jr nz, .some
    inc a
.some:
    ld [wLinesOnScreen], a
    ; Last top line: total - lines on screen, or 0.
    ld hl, wTmp32
    call Byte32
    ld hl, wLastTop
    ld de, wTotal
    call Copy4
    ld hl, wLastTop
    ld de, wTmp32
    call Sub32
    jr nc, .last
    ld hl, wLastTop
    call Zero4
.last:
    ld hl, wTop
    ld de, wLastTop
    call Cmp32
    ret c
    ld hl, wTop
    ld de, wLastTop
    jp Copy4

; GoTarget: make wTarget (kept within the book) the top line.
GoTarget:
    ld hl, wTarget
    ld de, wLastTop
    call Cmp32
    jr c, .within
    ld hl, wTarget
    ld de, wLastTop
    call Copy4
.within:
    ld hl, wTarget
    ld de, wTop
    call Cmp32
    ret z
    ld hl, wTop
    ld de, wTarget
    call Copy4
    jp SetDirty

SetDirty:
    ld a, 1
    ld [wDirty], a
    ret

; Step: move by the scroll setting, down if wDown is set.
Step:
    ld a, [wMode]
    cp MODE_CHAPTER
    jr c, .lines
    ld b, FLAG_CHAPTER
    jr z, .mark
    ld b, FLAG_VOLUME
.mark:
    ld a, b
    ld [wFlag], a
    call FindMark
    jp GoTarget
.lines:
    and a                   ; MODE_LINE
    ld a, 1
    jr z, .amount
    ld a, [wLinesOnScreen]
.amount:
    ld hl, wTmp32
    call Byte32
    ld hl, wTarget
    ld de, wTop
    call Copy4
    ld a, [wDown]
    and a
    jr z, .back
    ld hl, wTarget
    ld de, wTmp32
    call Add32
    jp GoTarget
.back:
    ld hl, wTarget
    ld de, wTmp32
    call Sub32
    jp nc, GoTarget
    ld hl, wTarget
    call Zero4
    jp GoTarget

; ModeAvailable: nz if scroll setting a can be used (chapters and volumes
; only in books with them).
ModeAvailable:
    cp MODE_CHAPTER
    jr c, .yes
    ld b, FLAG_CHAPTER
    jr z, .check
    ld b, FLAG_VOLUME
.check:
    ld a, [wMarks]
    and b
    ret
.yes:
    or 1
    ret

; ChangeMode: the next (wDown set) or previous scroll setting there is.
ChangeMode:
    ld c, 4
.loop:
    ld a, [wDown]
    and a
    ld a, [wMode]
    jr z, .prev
    inc a
    jr .wrap
.prev:
    dec a
.wrap:
    and 3
    ld [wMode], a
    push bc
    call ModeAvailable
    pop bc
    jr nz, .done
    dec c
    jr nz, .loop
.done:
    jp SetDirty

; ---- Keys

; ReadKeys: wHeld, and in wPressed the keys newly down, with Up and Down
; repeating while held.
ReadKeys:
    ld a, $20               ; the direction keys
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    cpl
    and $0F
    swap a
    ld b, a
    ld a, $10               ; the buttons
    ldh [rP1], a
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    ldh a, [rP1]
    cpl
    and $0F
    or b
    ld b, a
    ld a, $30
    ldh [rP1], a
    ld a, [wHeld]
    cpl
    and b
    ld [wPressed], a
    ld a, b
    ld [wHeld], a
    and (1 << KEY_UP) | (1 << KEY_DOWN)
    jr z, .reset
    ld a, [wPressed]
    and (1 << KEY_UP) | (1 << KEY_DOWN)
    jr nz, .reset
    ld a, [wHeldFor]
    inc a
    cp 250
    jr c, .count
    ld a, REPEAT_DELAY + 4 * 50
.count:
    ld [wHeldFor], a
    sub REPEAT_DELAY
    ret c
    and REPEAT_EVERY - 1
    ret nz
    ld a, b
    and (1 << KEY_UP) | (1 << KEY_DOWN)
    ld b, a
    ld a, [wPressed]
    or b
    ld [wPressed], a
    ret
.reset:
    xor a
    ld [wHeldFor], a
    ret

HandleKeys:
    ld a, [wTaken]
    and a
    ret z
    ld b, a
    ld a, [wScreen]
    cp SCREEN_SPLASH
    jp z, NextSplash
    cp SCREEN_COVER
    jr nz, .notcover
    ld a, SCREEN_TEXT
    ld [wScreen], a
    jp SetDirty
.notcover:
    cp SCREEN_MARKS
    jp z, MarksKeys
    cp SCREEN_SETTINGS
    jp z, SettingsKeys
    ld a, b
    ld [wKeys], a
    bit KEY_START, a
    ld a, SCREEN_MARKS
    jp nz, OpenMenu
    ld a, [wKeys]
    bit KEY_SELECT, a
    ld a, SCREEN_SETTINGS
    jp nz, OpenMenu
    ld a, [wCursor]
    and a
    jp nz, CursorKeys
    ld a, [wKeys]
    bit KEY_DOWN, a
    jr z, .notdown
    ld a, 1
    ld [wDown], a
    call Step
.notdown:
    ld a, [wKeys]
    bit KEY_UP, a
    jr z, .notup
    xor a
    ld [wDown], a
    call Step
.notup:
    ld a, [wKeys]
    bit KEY_RIGHT, a
    jr z, .notright
    ld a, 1
    ld [wDown], a
    call ChangeMode
.notright:
    ld a, [wKeys]
    bit KEY_LEFT, a
    jr z, .notleft
    xor a
    ld [wDown], a
    call ChangeMode
.notleft:
    ld a, [wKeys]
    bit KEY_A, a
    jr z, .nota
    ld a, 1                 ; choose a link (if there are none, Render
    ld [wCursor], a         ; turns this off again)
    xor a
    ld [wCursorLink], a
    call SetDirty
.nota:
    ld a, [wKeys]
    bit KEY_B, a
    ret z
    jp Back

; ---- Colours

; ApplyScheme: the palette of colour scheme wScheme (ink, white on black,
; sepia, night), at a vertical blank.
ApplyScheme:
    ldh a, [rLCDC]
    bit 7, a
    call nz, WaitVBlank
    call SetBgp
    ldh [rBGP], a
    ldh a, [hIsCGB]
    and a
    ret z
    ld a, [wScheme]
    and 3
    add a
    add a                   ; 4 bytes a scheme
    ld e, a
    ld hl, CgbSchemes
    add hl, de
    ld a, $80               ; palette 0, colour 0, then on
    ldh [rBCPS], a
    ; Palette 0 (plane 0): paper, ink, paper, ink. Palette 1 (plane 1):
    ; paper, paper, ink, ink.
    ld de, CgbOrder
    ld c, 8
.colour:
    ld a, [de]
    inc de
    push hl
    add l
    ld l, a
    adc h
    sub l
    ld h, a
    ld a, [hl+]
    ldh [rBCPD], a
    ld a, [hl]
    ldh [rBCPD], a
    pop hl
    dec c
    jr nz, .colour
    ret

CgbOrder:
    db 0, 2, 0, 2, 0, 0, 2, 2

; SetBgp: a = hBGP = the original Game Boy's palette for scheme wScheme,
; showing plane hFront.
SetBgp:
    ld a, [wScheme]
    and 3
    add a
    ld e, a
    ldh a, [hFront]
    add e
    ld e, a
    ld d, 0
    ld hl, DmgSchemes
    add hl, de
    ld a, [hl]
    ldh [hBGP], a
    ret

; Each scheme's paper and ink as shades: BGP showing plane 0 (colours 0
; and 2 paper, 1 and 3 ink), then plane 1 (0 and 1 paper, 2 and 3 ink).
MACRO dmg_scheme
    db \1 | (\2 << 2) | (\1 << 4) | (\2 << 6)
    db \1 | (\1 << 2) | (\2 << 4) | (\2 << 6)
ENDM
DmgSchemes:
    dmg_scheme 0, 3         ; black on white
    dmg_scheme 3, 0         ; white on black
    dmg_scheme 1, 3         ; black on light grey
    dmg_scheme 3, 1         ; light grey on black

; Paper and ink as BGR555.
MACRO rgb
    dw (\1 >> 3) | ((\2 >> 3) << 5) | ((\3 >> 3) << 10)
ENDM
CgbSchemes:
    rgb 248, 244, 232
    rgb 24, 24, 24
    rgb 0, 0, 0
    rgb 224, 224, 224
    rgb 232, 216, 176
    rgb 72, 48, 24
    rgb 0, 0, 0
    rgb 200, 136, 40

; ---- Drawing

; Render: draw the screen into wBuffer.
Render:
    call ClearBuffer
    ld a, TEXT_LEFT         ; a pixel of paper left of the text, as Makebook
    ld [wPenOffset], a
    ld a, [wScreen]
    cp SCREEN_COVER
    jp z, RenderCover
    cp SCREEN_MARKS
    jp z, RenderMarks
    cp SCREEN_SETTINGS
    jp z, RenderSettings

    ; Lines on screen: as many as fit, or to the end of the book.
    ld hl, wTmp32
    ld de, wTotal
    call Copy4
    ld hl, wTmp32
    ld de, wTop
    call Sub32
    ld a, [wTmp32 + 1]
    ld b, a
    ld a, [wTmp32 + 2]
    or b
    ld b, a
    ld a, [wLinesOnScreen]
    jr nz, .count           ; more than 255 lines left
    ld a, [wTmp32]
    ld b, a
    ld a, [wLinesOnScreen]
    cp b
    jr c, .count
    ld a, b
.count:
    and a
    jr z, .bar
    ld [wCount], a
    ld hl, wTarget
    ld de, wTop
    call Copy4
    call SeekLine
    xor a
    ld [wPenY], a
    ld [wLinkCount], a
.line:
    ldh a, [hPreparing]     ; drawing ahead: stop for other keys
    and a
    jr z, .draw
    ldh a, [hStopFor]
    ld b, a
    ldh a, [hQueuedKeys]
    and b
    jr z, .draw
    ld a, 1
    ldh [hStopped], a
    ret
.draw:
    call NextLine
    jr c, .bar
    call SelectGlyphs
    call DrawLine
    ld a, [wLineHeight]
    ld b, a
    ld a, [wPenY]
    add b
    ld [wPenY], a
    ld a, [wCount]
    dec a
    ld [wCount], a
    jr nz, .line
.bar:
    call ShowCursor
    xor a
    ld [wPenOffset], a
    ld a, [wBars]
    and a
    ret z
    jp DrawBar

; RenderCover: the title rows (the first two of sector 1), centred.
RenderCover:
    call RecFirst
    ret c
    call IterAtRecord
    ld a, [wLineHeight]
    ld b, a
    ld a, SCREEN_H / 2 - 2
    sub b
    ld [wPenY], a
    call .row
    ld a, SCREEN_H / 2 + 2
    ld [wPenY], a
.row:
    call NextLine
    ret c
    call SelectGlyphs
    call MeasureLine
    ld b, a
    ld a, SCREEN_W
    sub b
    jr nc, .fits
    xor a
.fits:
    srl a
    ld [wPenOffset], a
    call DrawLine
    xor a
    ld [wPenOffset], a
    ret

; DrawBar: the scroll settings (the chosen one marked) and how far through
; the book the screen is, light on dark at the bottom.
DrawBar:
    call SelectGlyphs
    ld a, [wBarHeight]
    ld b, a
    ld a, SCREEN_H
    sub b
    ld [wBarTop], a
    inc a
    ld [wPenY], a
    ld a, 3
    ld [wPenX], a
    xor a
    ld [wBarMode], a
    ld [wSelStart], a
    ld [wSelEnd], a
    ld a, [wCursor]         ; choosing a link: say so, as the GBA reader does
    and a
    jr z, .mode
    ld hl, TextLinks
    call DrawText
    jr .percent
.mode:
    ld a, [wBarMode]
    call ModeAvailable
    jr z, .nextmode
    ld a, [wPenX]
    ld [wTmp], a
    ld a, [wBarMode]
    ld hl, ModeNames
    call DrawLabel
    ld a, [wMode]
    ld b, a
    ld a, [wBarMode]
    cp b
    jr nz, .notsel
    ld a, [wTmp]
    sub 2
    ld [wSelStart], a
    ld a, [wPenX]
    add 2
    ld [wSelEnd], a
.notsel:
    ld a, [wPenX]
    add 6
    ld [wPenX], a
.nextmode:
    ld a, [wBarMode]
    inc a
    ld [wBarMode], a
    cp 4
    jr nz, .mode

    ; How far: "nn%", right-aligned.
.percent:
    call Percent
    ld hl, wNumber
    call WriteNumber
    ld hl, wNumber
    call TextWidth
    ld b, a
    ld a, SCREEN_W - 3
    sub b
    ld [wPenX], a
    ld hl, wNumber
    call DrawText

    ; Light on dark, and the chosen setting dark on light.
    ld a, [wBarTop]
    ld [wInvY], a
    ld a, [wBarHeight]
    ld [wInvH], a
    xor a
    ld [wInvX0], a
    ld a, SCREEN_W
    ld [wInvX1], a
    call Invert
    ld a, [wSelEnd]
    and a
    ret z
    ld [wInvX1], a
    ld a, [wSelStart]
    ld [wInvX0], a
    jp Invert

ModeNames:
    dw .line, .page, .chapter, .volume
.line:      db "Line", 0
.page:      db "Page", 0
.chapter:   db "Chap", 0
.volume:    db "Vol", 0

; Percent: a = how far through the book the bottom of the screen is.
Percent:
    ld a, [wLinesOnScreen]
    ld hl, wPct
    call Byte32
    ld hl, wPct
    ld de, wTop
    call Add32
; PercentLine: a = line wPct × 100 / the line count, at most 100.
PercentLine:
    ld hl, wPct
    ld de, wTotal
    call Cmp32
    ld a, 100
    ret nc
    ; wAcc = lines × 100 (× 4, + × 32, + × 64), wDiv = the count × 64.
    ld hl, wAcc
    ld de, wPct
    call Copy4
    ld hl, wAcc
    call Shl32
    ld hl, wAcc
    call Shl32
    ld hl, wDiv
    ld de, wAcc
    call Copy4
    ld c, 3
.x32:
    push bc
    ld hl, wDiv
    call Shl32
    pop bc
    dec c
    jr nz, .x32
    ld hl, wAcc
    ld de, wDiv
    call Add32
    ld hl, wDiv
    call Shl32
    ld hl, wAcc
    ld de, wDiv
    call Add32
    ld hl, wDiv
    ld de, wTotal
    call Copy4
    ld c, 6
.x64:
    push bc
    ld hl, wDiv
    call Shl32
    pop bc
    dec c
    jr nz, .x64
    ; Long division: seven bits of quotient (it is below 100).
    ld bc, $0700            ; b: bits left, c: the quotient
.div:
    sla c
    push bc
    ld hl, wAcc
    ld de, wDiv
    call Cmp32
    jr c, .less
    call Sub32
    pop bc
    inc c
    push bc
.less:
    ld hl, wDiv + 3
    call Shr32
    pop bc
    dec b
    jr nz, .div
    ld a, c
    ret

; Shl32: [hl] <<= 1.
Shl32:
    sla [hl]
    inc hl
    rl [hl]
    inc hl
    rl [hl]
    inc hl
    rl [hl]
    ret

; Shr32: [hl - 3] >>= 1, hl at its top byte.
Shr32:
    srl [hl]
    dec hl
    rr [hl]
    dec hl
    rr [hl]
    dec hl
    rr [hl]
    ret

; WriteNumber: a (0-255) at hl as decimal and '%', ended by 0.
WriteNumber:
    call WriteDigits
    ld a, '%'
    ld [hl+], a
    xor a
    ld [hl], a
    ret

; WriteDigits: a (0-255) at hl as decimal, hl after it.
WriteDigits:
    ld c, 0                 ; a digit has been written
    ld b, 100
    call .digit
    ld b, 10
    call .digit
    add '0'
    ld [hl+], a
    ret
.digit:
    ld d, '0'
.count:
    cp b
    jr c, .counted
    sub b
    inc d
    jr .count
.counted:
    ld e, a
    ld a, d
    cp '0'
    jr nz, .write
    ld a, c
    and a
    jr z, .skip
    ld a, d
.write:
    ld [hl+], a
    ld c, 1
.skip:
    ld a, e
    ret

; DrawLine: the line in wLine at (0, wPenY), the glyph bank selected.
; `01 x` sets the pen, `80 n` is glyph $60 + n, $20-$7F glyph c - $20;
; other bytes are skipped.
DrawLine:
    xor a
    ld [wPenX], a
    ld [wSpanOpen], a
    ld hl, wLine
    ld a, [hl+]
    ld b, a
.loop:
    ld a, b
    and a
    jp z, SpanEnd           ; the line's end ends a link
    ld a, [hl+]
    dec b
    cp $01
    jr z, .pen
    cp $03
    jr z, .picture
    cp $04
    jr z, .link
    cp $80
    jr z, .extra
    jr nc, .loop
    sub $20
    jr c, .loop
    ld e, a
    ld d, 0
.draw:
    push hl
    push bc
    call DrawGlyph
    pop bc
    pop hl
    jr .loop
.pen:
    ld a, b
    and a
    ret z
    ld a, [hl+]
    dec b
    ld [wPenX], a
    jr .loop
.extra:
    ld a, b
    and a
    ret z
    ld a, [hl+]
    dec b
    add $60
    ld e, a
    ld a, 0
    adc 0
    ld d, a
    jr .draw
.picture:                   ; `03 nnnn s`: line s of picture n
    ld a, b
    cp 3
    ret c
    ld a, [hl+]
    ld e, a
    ld a, [hl+]
    ld d, a
    ld a, [hl+]
    dec b
    dec b
    dec b
    push hl
    push bc
    call DrawStrip
    pop bc
    pop hl
    jp .loop
.link:                      ; `04 00` ends a link, `04 01 nnnn` starts one
    ld a, b
    and a
    ret z
    ld a, [hl+]
    dec b
    push hl
    push bc
    and a
    jr z, .end
    pop bc
    pop hl
    ld a, b
    cp 4
    ret c
    inc hl                  ; the link's number, big-endian: the low 16 bits
    inc hl
    ld a, [hl+]
    ld d, a
    ld a, [hl+]
    ld e, a
    dec b
    dec b
    dec b
    dec b
    push hl
    push bc
    call SpanStart
    jr .linked
.end:
    call SpanEnd
.linked:
    pop bc
    pop hl
    jr .loop

; DrawStrip: line a of picture de (as many rows as a line has, or as are
; left of it) at wPenY, ORed into wBuffer; then the glyph bank is selected
; again. Pictures are kept by screen column, placed already (see "Pictures"
; in docs/reader-gb.md).
DrawStrip:
    ldh [hStrip], a
    ld a, [H_PICTURE_COUNT]
    ld l, a
    ld a, [H_PICTURE_COUNT + 1]
    ld h, a
    ld a, e
    sub l
    ld a, d
    sbc h
    ret nc                  ; no such picture
    push de
    ld a, [H_PICTURE_BANK]
    ld e, a
    ld a, [H_PICTURE_BANK + 1]
    ld d, a
    call SwitchBank
    pop hl
    add hl, hl
    add hl, hl
    add hl, hl
    ld de, $4000
    add hl, de
    ld a, [hl+]
    ldh [hPicBank], a
    ld a, [hl+]
    ldh [hPicBank + 1], a
    ld a, [hl+]
    ldh [hPicSrc], a
    ld a, [hl+]
    ldh [hPicSrc + 1], a
    ld a, [hl+]
    ldh [hPicCol], a
    ld a, [hl+]
    ldh [hPicCols], a
    ld a, [hl+]
    ldh [hPicHeight], a
    ld a, [hl]
    ldh [hPicHeight + 1], a
    ; Its first row here: the line × the line height.
    ld hl, 0
    ld a, [wLineHeight]
    ld e, a
    ld d, 0
    ldh a, [hStrip]
    and a
    jr z, .first
.times:
    add hl, de
    dec a
    jr nz, .times
.first:
    ; Rows: a line's, or what is left of the picture, if fewer; and no
    ; further than the screen's bottom.
    ld a, [wLineHeight]
    ld b, a
    ldh a, [hPicHeight]
    sub l
    ld c, a
    ldh a, [hPicHeight + 1]
    sbc h
    jp c, SelectGlyphs
    jr nz, .rows            ; 256 or more left
    ld a, c
    and a
    jp z, SelectGlyphs
    cp b
    jr nc, .rows
    ld b, a
.rows:
    ld a, [wPenY]
    cp SCREEN_H
    jp nc, SelectGlyphs
    ld c, a
    ld a, SCREEN_H
    sub c
    cp b
    jr nc, .fits
    ld b, a
.fits:
    ld a, b
    ldh [hPicRows], a
    ldh a, [hPicSrc]        ; the first column's first row
    add l
    ldh [hPicSrc], a
    ldh a, [hPicSrc + 1]
    adc h
    ldh [hPicSrc + 1], a
    ldh a, [hPicBank]
    ld e, a
    ldh a, [hPicBank + 1]
    ld d, a
    call SwitchBank
.column:
    ldh a, [hPicCol]
    ld b, a
    ld a, [wPenY]
    ld c, a
    call BufferAddress
    ldh a, [hPicSrc]
    ld e, a
    ldh a, [hPicSrc + 1]
    ld d, a
    ldh a, [hPicRows]
    ld b, a
    ld a, c
    cp SPLIT_Y
    jr nc, .last            ; all in the bottom half
    ld a, SPLIT_Y
    sub c                   ; rows left in the top half
    cp b
    jr nc, .last            ; all in the top half
    ld c, a
    ld a, b
    sub c
    ldh [hPicRest], a
    ld b, c
    call .run
    push de
    ldh a, [hPicCol]
    ld b, a
    ld a, SPLIT_Y
    call BufferAddress
    pop de
    ldh a, [hPicRest]
    ld b, a
.last:
    call .run
    ldh a, [hPicHeight]     ; on to the next column
    ld e, a
    ldh a, [hPicHeight + 1]
    ld d, a
    ldh a, [hPicSrc]
    ld l, a
    ldh a, [hPicSrc + 1]
    ld h, a
    add hl, de
    ld a, l
    ldh [hPicSrc], a
    ld a, h
    ldh [hPicSrc + 1], a
    ldh a, [hPicCol]
    inc a
    ldh [hPicCol], a
    ldh a, [hPicCols]
    dec a
    ldh [hPicCols], a
    jr nz, .column
    jp SelectGlyphs
; .run: b rows (1 or more) from de, ORed into the column at hl.
.run:
    ld a, [de]
    inc de
    or [hl]
    ld [hl+], a
    inc hl
    dec b
    jr nz, .run
    ret

; MeasureLine: a = the width of the line in wLine (the pen at its end).
MeasureLine:
    ld c, 0
    ld hl, wLine
    ld a, [hl+]
    ld b, a
.loop:
    ld a, b
    and a
    jr z, .done
    ld a, [hl+]
    dec b
    cp $01
    jr z, .pen
    cp $03
    jr z, .picture
    cp $04
    jr z, .link
    cp $80
    jr z, .extra
    jr nc, .loop
    sub $20
    jr c, .loop
    ld e, a
    ld d, 0
.add:
    push hl
    push bc
    call GlyphWidth
    pop bc
    pop hl
    add c
    jr nc, .sum
    ld a, $FF
.sum:
    ld c, a
    jr .loop
.pen:
    ld a, b
    and a
    jr z, .done
    ld a, [hl+]
    dec b
    ld c, a
    jr .loop
.extra:
    ld a, b
    and a
    jr z, .done
    ld a, [hl+]
    dec b
    add $60
    ld e, a
    ld a, 0
    adc 0
    ld d, a
    jr .add
.picture:                   ; skip `03 nnnn s`
    ld a, b
    cp 3
    jr c, .done
    inc hl
    inc hl
    inc hl
    sub 3
    ld b, a
    jr .loop
.link:                      ; skip `04 00` and `04 01 nnnn`
    ld a, b
    and a
    jr z, .done
    ld a, [hl+]
    dec b
    and a
    jr z, .loop
    ld a, b
    cp 4
    jr c, .done
    inc hl
    inc hl
    inc hl
    inc hl
    sub 4
    ld b, a
    jr .loop
.done:
    ld a, c
    ret

; DrawText: the ASCII string at hl (ended by 0) at (wPenX, wPenY).
DrawText:
    ld a, [hl+]
    and a
    ret z
    sub $20
    ld e, a
    ld d, 0
    push hl
    call DrawGlyph
    pop hl
    jr DrawText

; TextWidth: a = the width of the ASCII string at hl.
TextWidth:
    ld c, 0
.loop:
    ld a, [hl+]
    and a
    jr z, .done
    sub $20
    ld e, a
    ld d, 0
    push hl
    push bc
    call GlyphWidth
    pop bc
    pop hl
    add c
    ld c, a
    jr .loop
.done:
    ld a, c
    ret

; GlyphAddress: hl = the record of glyph de in the glyph bank.
GlyphAddress:
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, de
    ld de, $4000
    add hl, de
    ret

; GlyphWidth: a = how far glyph de moves the pen (0 for a combining one).
GlyphWidth:
    call GlyphAddress
    ld a, [hl]
    bit 7, a
    jr nz, .combining
    and $1F
    ret
.combining:
    xor a
    ret

; ClearBuffer: clear wBuffer.
ClearBuffer:
    ld hl, wBuffer
    ld b, BUFFER_LEN / 16
    xor a
.loop:
REPT 16
    ld [hl+], a
ENDR
    dec b
    jr nz, .loop
    ret

; ScanGlyphs: for DrawGlyph, how far each glyph moves the pen
; (wGlyphAdvance) and its extent (wGlyphInfo, 4 bytes a glyph): how many
; rows have pixels, the first of them, and its left and right bytes ORed
; down the rows.
ScanGlyphs:
    ld a, [wLineHeight]     ; links' underline: below the font's rows, if
    dec a                   ; there is room
    ld b, a
    ld a, [wFontHeight]
    cp b
    jr c, .under
    ld a, b
.under:
    ld [wUnderline], a
    ld a, [wLineHeight]     ; rows drawn: the line height, at most 16
    cp 17
    jr c, .rows
    ld a, 16
.rows:
    ld [wGlyphRows], a
    call SelectGlyphs
    ld de, 0
.glyph:
    push de
    call GlyphAddress
    inc hl
    pop de
    push de
    ld bc, 0                ; c, b: the bytes ORed
    ld a, $FF
    ld [wScanTop], a
    xor a
    ld [wScanRow], a
    ld [wScanLast], a
    ld a, [wGlyphRows]
    and a
    jr z, .store
.row:
    ld a, [hl+]
    ld d, a
    or c
    ld c, a
    ld a, [hl+]
    ld e, a
    or b
    ld b, a
    ld a, d
    or e
    jr z, .blank
    ld a, [wScanRow]
    ld [wScanLast], a
    ld a, [wScanTop]
    inc a
    jr nz, .blank
    ld a, [wScanRow]
    ld [wScanTop], a
.blank:
    ld a, [wGlyphRows]
    ld d, a
    ld a, [wScanRow]
    inc a
    ld [wScanRow], a
    cp d
    jr nz, .row
.store:
    pop de
    ; rows (0 if none), the first row, the bytes ORed
    ld a, [wScanTop]
    ld l, a
    ld h, 0
    inc a
    jr z, .empty
    ld a, [wScanLast]
    sub l
    inc a
    ld h, a
.empty:
    push hl
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    push de
    ld de, wGlyphInfo
    add hl, de
    pop de
    pop af                  ; a: rows, f: (the first row)
    ld [hl+], a
    ld a, [wScanTop]
    ld [hl+], a
    ld a, c
    ld [hl+], a
    ld a, b
    ld [hl], a
    ; how far it moves the pen (0 for a combining glyph)
    push de
    call GlyphAddress
    ld a, [hl]
    pop de
    bit 7, a
    jr z, .moves
    xor a
.moves:
    and $1F
    ld hl, wGlyphAdvance
    add hl, de
    ld [hl], a
    inc de
    ld a, d
    cp HIGH(GLYPHS)
    jp nz, .glyph
    ld a, e
    cp LOW(GLYPHS)
    jp nz, .glyph
    ld a, $FF               ; DrawGlyph's line: none yet
    ldh [hLineY], a
    ldh [hLineOff], a
    ret

; BufferAddress: hl = the byte of column b at line a. Keeps bc, de.
BufferAddress:
    ld hl, wBuffer
    cp SPLIT_Y
    jr c, .top
    sub SPLIT_Y
    ld hl, wBuffer + 1
.top:
    add a
    add l
    ld l, a
    adc h
    sub l
    ld h, a
    push de
    ld a, b
    add a
    ld e, a
    ld d, 0
    push hl
    ld hl, ColumnOffsets
    add hl, de
    ld a, [hl+]
    ld e, a
    ld d, [hl]
    pop hl
    add hl, de
    pop de
    ret

ColumnOffsets:
FOR COL, COLUMNS
    dw COL * COL_BYTES
ENDR

; DrawGlyph's parts in one half. PART spill, hOrN, byte: if byte (0 left,
; 1 right) of the glyph's rows has pixels in this column (spill 0: shifted
; right into it; 1: the bits shifted out of the column before), OR them in.
MACRO PART
    ldh a, [hPage]
IF \1
    inc a
ENDC
    ld h, a
    ldh a, [\2]
    ld l, a
    ld a, [hl]
    and a
    jr z, .skip\@
    ld a, h
    ldh [hTable], a
    ldh a, [hSrc]
    ld c, a
    ldh a, [hSrc + 1]
    ld b, a
IF \3
    inc bc
ENDC
    call RunPart
.skip\@:
ENDM

; NEXT_COLUMN: on to the next column, or done if it is off the screen.
MACRO NEXT_COLUMN
    ldh a, [hCol]
    inc a
    cp COLUMNS
    jp nc, .done
    ldh [hCol], a
    ldh a, [hDst]
    add COL_BYTES
    ldh [hDst], a
    jr nc, .same\@
    ldh a, [hDst + 1]
    inc a
    ldh [hDst + 1], a
.same\@:
ENDM

; DrawGlyph: glyph de at (wPenX + wPenOffset, wPenY), the glyph bank
; selected; wPenX moves on by its width.
;
; A glyph's rows are two bytes, 16 pixels; at a pen x of 8 × column + shift
; they cover columns column to column + 2. Each of the two bytes of a row
; goes into two columns: shifted right by the shift into its own, and the
; bits shifted out into the next. The shifts are looked up (ShiftTables),
; and each of those four parts is drawn down the glyph's rows in one go, or
; skipped when it has no pixels (from the glyph's extent, see ScanGlyphs).
DrawGlyph:
    ld hl, wGlyphAdvance
    add hl, de
    ld a, [hl]
    ldh [hAdvance], a
    ld a, [wPenOffset]
    ld b, a
    ld a, [wPenX]
    add b
    jp c, .done
    cp SCREEN_W
    jp nc, .done
    ld b, a
    ldh a, [hAdvance]       ; only if it ends by wClip
    add b
    ld c, a
    ld a, [wClip]
    cp c
    jp c, .done
    ld a, b
    cp SCREEN_W - 16
    jp nc, .general         ; near the right edge
    ldh a, [hLineY]
    ld c, a
    ld a, [wPenY]
    cp c
    call nz, LineSetup
    ldh a, [hLineOff]
    cp $FF
    jp z, .general          ; the line is not all in one half

    ; Nearly always: the line in one half, the glyph's pixels in its left
    ; byte, and its rows and the column bytes they go to not crossing a
    ; page. Then it is drawn into its column and the next by OrRowsFast.
    ld c, a                 ; c: the line's place in a column
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    ld a, l
    add LOW(wGlyphInfo)
    ld l, a
    ld a, h
    adc HIGH(wGlyphInfo)
    ld h, a
    ld a, [hl+]
    and a
    jp z, .done             ; no pixels
    ldh [hRows], a
    ld a, [hl+]
    add a
    ldh [hFirst2], a        ; 2 × the first row
    add c
    ld c, a                 ; the first row's place in a column
    ld a, [hl+]
    ldh [hOr0], a
    ld a, [hl]
    and a
    jp nz, .general         ; pixels in the right byte
    ; The first row's byte in its column.
    ld a, b
    and $F8
    rrca
    rrca
    add LOW(ColumnBase)
    ld l, a
    ld h, HIGH(ColumnBase)
    ld a, [hl+]
    ld h, [hl]
    add c
    ld l, a
    jr nc, .dst
    inc h
.dst:
    ldh a, [hRows]
    add a
    dec a
    ld c, a                 ; c: the bytes a run spans, less 1
    add l
    jp c, .general
    ld a, l
    add COL_BYTES
    add c
    jp c, .general          ; (in the next column)
    ld a, l
    ldh [hDst], a
    ld a, h
    ldh [hDst + 1], a
    ; The first row's bytes: the record ($4000 + 33 × glyph) + 1 + 2 × row.
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, de
    ldh a, [hFirst2]
    inc a
    add l
    ld l, a
    ld a, h
    adc $40
    ld h, a
    ld a, l
    add c
    jp c, .general
    ; The run's entry into OrRowsFast, 8 bytes a row.
    ldh a, [hRows]
    ld c, a
    ld a, 16
    sub c
    add a
    add a
    add a
    add LOW(OrRowsFast)
    ld e, a
    ld a, 0
    adc HIGH(OrRowsFast)
    ld d, a
    ; Which columns have pixels: c its own, b the next.
    ld a, b
    and 7
    add a
    add HIGH(ShiftTables)
    ldh [hPage], a
    push hl
    ld h, a
    ldh a, [hOr0]
    ld l, a
    ld c, [hl]
    inc h
    ld b, [hl]
    pop hl
    ld a, c
    and a
    jr z, .next
    push hl                 ; the rows
    push de                 ; the entry
    push bc
    ld bc, .ran
    push bc                 ; where the run returns to
    push de                 ; ... from the entry
    ld b, h
    ld c, l
    ldh a, [hPage]
    ld d, a
    ldh a, [hDst]
    ld l, a
    ldh a, [hDst + 1]
    ld h, a
    ret
.ran:
    pop bc
    pop de
    pop hl
.next:
    ld a, b
    and a
    jp z, .done
    ld bc, .done
    push bc
    push de
    ld b, h
    ld c, l
    ldh a, [hPage]
    inc a
    ld d, a
    ldh a, [hDst]
    add COL_BYTES
    ld l, a
    ldh a, [hDst + 1]
    adc 0
    ld h, a
    ret

.general:
    ld a, b
    and 7
    add a
    add HIGH(ShiftTables)
    ldh [hPage], a
    ld a, b
    srl a
    srl a
    srl a
    ldh [hCol], a

    ; Its extent: rows, the first row, the two bytes ORed down the rows.
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    ld bc, wGlyphInfo
    add hl, bc
    ld a, [hl+]
    and a
    jp z, .done
    ldh [hRows], a
    ld a, [hl+]
    ld c, a                 ; the first row
    ld a, [hl+]
    ldh [hOr0], a
    ld a, [hl]
    ldh [hOr1], a

    ; The first row's bytes: the record ($4000 + 33 × glyph) + 1 + 2 × row.
    ld h, d
    ld l, e
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, de
    ld de, $4001
    add hl, de
    ld a, c
    add a
    add l
    ldh [hSrc], a
    ld a, 0
    adc h
    ldh [hSrc + 1], a

    ; The first row's line, and the rows that fit on the screen.
    ld a, [wPenY]
    add c
    jp c, .done
    cp SCREEN_H
    jp nc, .done
    ld c, a
    ld a, SCREEN_H
    sub c
    ld d, a
    ldh a, [hRows]
    cp d
    jr c, .fits
    ld a, d
.fits:
    ld e, a
    ; Rows in the top half, then in the bottom half (hRows2).
    ld d, 0
    ld a, c
    cp SPLIT_Y
    jr nc, .parts
    ld a, SPLIT_Y
    sub c                   ; rows left in the top half
    cp e
    jr nc, .parts
    ld d, a
    ld a, e
    sub d
    ld e, d
    ld d, a
.parts:
    ld a, e
    ldh [hRows], a
    ld a, d
    ldh [hRows2], a
    ; The first row's place in a column: 2 × line in the top half, 2 ×
    ; (line - 72) + 1 in the bottom half.
    ld a, c
    cp SPLIT_Y
    jr c, .top
    sub SPLIT_Y
    add a
    inc a
    jr .row
.top:
    add a
.row:
    ldh [hRowOff], a
    ldh a, [hCol]
    add a
    add LOW(ColumnBase)
    ld l, a
    ld h, HIGH(ColumnBase)
    ld a, [hl+]
    ldh [hBase], a
    ld a, [hl]
    ldh [hBase + 1], a

    ; The left byte into its column and the next, the right byte into the
    ; next and the one after.
    ldh a, [hRows2]
    and a
    jp nz, .split
    ; In one half (nearly always): each part is one run, from the same
    ; entry into OrRows, to the same place in each column.
    ldh a, [hRows]
    ld b, a
    ld a, 16
    sub b
    ld b, a
    add a
    add a
    add a
    add b                   ; 9 bytes a row
    add LOW(OrRows)
    ldh [hEntry], a
    ld a, 0
    adc HIGH(OrRows)
    ldh [hEntry + 1], a
    ldh a, [hRows]          ; ... and into OrRowsFast, 8 bytes a row
    ld b, a
    add a
    dec a
    ldh [hSpan], a          ; the bytes a run spans, less 1
    ld a, 16
    sub b
    add a
    add a
    add a
    add LOW(OrRowsFast)
    ldh [hEntryFast], a
    ld a, 0
    adc HIGH(OrRowsFast)
    ldh [hEntryFast + 1], a
    ldh a, [hBase]
    ld l, a
    ldh a, [hBase + 1]
    ld h, a
    ldh a, [hRowOff]
    add l
    ldh [hDst], a
    ld a, 0
    adc h
    ldh [hDst + 1], a
    PART 0, hOr0, 0
    NEXT_COLUMN
    PART 1, hOr0, 0
    PART 0, hOr1, 1
    NEXT_COLUMN
    PART 1, hOr1, 1
    jp .done
.split:
    ldh a, [hOr0]
    ld l, a
    ldh a, [hPage]
    ld h, a
    ld a, [hl]
    and a
    ld c, 0
    call nz, Pass
    call NextColumn
    jr c, .done
    ldh a, [hOr0]
    ld l, a
    ldh a, [hPage]
    inc a
    ld h, a
    ld a, [hl]
    and a
    ld c, 0
    call nz, Pass
    ldh a, [hOr1]
    ld l, a
    ldh a, [hPage]
    ld h, a
    ld a, [hl]
    and a
    ld c, 1
    call nz, Pass
    call NextColumn
    jr c, .done
    ldh a, [hOr1]
    ld l, a
    ldh a, [hPage]
    inc a
    ld h, a
    ld a, [hl]
    and a
    ld c, 1
    call nz, Pass
.done:
    ldh a, [hAdvance]
    ld b, a
    ld a, [wPenX]
    add b
    jr nc, .moved
    ld a, $FF
.moved:
    ld [wPenX], a
    ret

; LineSetup: for DrawGlyph, hLineY = wPenY (in a), and hLineOff = the
; line's place in a column if all its rows (wGlyphRows) are in one half of
; the screen, or $FF. Keeps de.
LineSetup:
    ldh [hLineY], a
    ld c, a
    ld a, [wGlyphRows]
    add c
    jr c, .no
    ld l, a                 ; the line's end
    ld a, c
    cp SPLIT_Y
    jr nc, .low
    ld a, SPLIT_Y
    cp l
    jr c, .no
    ld a, c
    add a
    jr .set
.low:
    ld a, SCREEN_H
    cp l
    jr c, .no
    ld a, c
    sub SPLIT_Y
    add a
    inc a
    jr .set
.no:
    ld a, $FF
.set:
    ldh [hLineOff], a
    ret

; NextColumn: on to the next column; carry if it is off the screen.
NextColumn:
    ldh a, [hCol]
    inc a
    ldh [hCol], a
    cp COLUMNS
    ccf
    ret c
    ldh a, [hBase]
    add COL_BYTES
    ldh [hBase], a
    ret nc
    ldh a, [hBase + 1]
    inc a
    ldh [hBase + 1], a
    and a                   ; no carry
    ret

; Pass: OR byte c (0 left, 1 right) of each of the glyph's rows, through the
; table at page h, into the column at hBase.
Pass:
    ld a, h
    ldh [hTable], a
    ldh a, [hSrc]
    add c
    ld e, a
    ldh a, [hSrc + 1]
    adc 0
    ld d, a
    ldh a, [hBase]
    ld l, a
    ldh a, [hBase + 1]
    ld h, a
    ldh a, [hRowOff]
    add l
    ld c, a
    ld a, 0
    adc h
    ld b, a
    ldh a, [hRows]
    call OrRun
    ldh a, [hRows2]
    and a
    ret z
    ldh a, [hBase]          ; de has gone on to the rows for the bottom
    inc a                   ; (column bases are even)
    ld c, a
    ldh a, [hBase + 1]
    ld b, a
    ldh a, [hRows2]
    jp OrRun

; RunPart: OR a run of rows from bc through table hTable into hDst: by
; OrRowsFast if neither the rows nor the column's bytes cross a 256-byte
; page, else by OrRows.
RunPart:
    ldh a, [hSpan]
    ld e, a
    add c
    jr c, .slow
    ldh a, [hDst]
    ld l, a
    add e
    jr c, .slow
    ldh a, [hEntryFast]
    ld e, a
    ldh a, [hEntryFast + 1]
    ld d, a
    push de
    ldh a, [hDst + 1]
    ld h, a
    ldh a, [hTable]
    ld d, a
    ret
.slow:
    ld d, b
    ld e, c
    ldh a, [hDst]
    ld c, a
    ldh a, [hDst + 1]
    ld b, a
    ldh a, [hEntry]
    ld l, a
    ldh a, [hEntry + 1]
    ld h, a
    push hl
    ldh a, [hTable]
    ld h, a
    ret

; OrRowsFast: rows from bc (every second byte) through the table at page d,
; ORed into hl (every second byte), none crossing a page.
OrRowsFast:
REPT 16
    ld a, [bc]
    inc c
    inc c
    ld e, a
    ld a, [de]
    or [hl]
    ld [hl+], a
    inc l
ENDR
    ret

; OrRun: a rows (1-16), from de (every second byte) through the table at
; page hTable, ORed into bc (every second byte). de and bc move on.
OrRun:
    ld l, a
    ld a, 16
    sub l
    ld l, a
    add a
    add a
    add a
    add l                   ; 9 bytes a row
    add LOW(OrRows)
    ld l, a
    ld a, 0
    adc HIGH(OrRows)
    ld h, a
    push hl
    ldh a, [hTable]
    ld h, a
    ret
OrRows:
REPT 16
    ld a, [de]
    inc de
    inc de
    ld l, a
    ld a, [bc]
    or [hl]
    ld [bc], a
    inc bc
    inc bc
ENDR
    ret

; Invert: flip the pixels from wInvX0 to wInvX1 (not included), lines
; wInvY to wInvY + wInvH.
Invert:
    ld a, [wInvX0]
    srl a
    srl a
    srl a
    ld [wInvCol], a
    ld a, [wInvX1]
    dec a
    srl a
    srl a
    srl a
    ld [wInvLast], a
.column:
    ; The column's mask: from wInvX0 in the first, to wInvX1 in the last.
    ld d, $FF
    ld a, [wInvX0]
    srl a
    srl a
    srl a
    ld b, a
    ld a, [wInvCol]
    cp b
    jr nz, .notfirst
    ld a, [wInvX0]
    and 7
    jr z, .notfirst
.left:
    srl d
    dec a
    jr nz, .left
.notfirst:
    ld a, [wInvLast]
    ld b, a
    ld a, [wInvCol]
    cp b
    jr nz, .masked
    ld a, [wInvX1]
    dec a
    and 7
    cpl
    add 8                   ; 7 - ((x1 - 1) & 7)
    jr z, .masked
    ld e, $FF
.right:
    sla e
    dec a
    jr nz, .right
    ld a, d
    and e
    ld d, a
.masked:
    ld a, [wInvCol]
    ld b, a
    ld a, [wInvY]
    ld c, a
    call BufferAddress
    ld a, [wInvH]
    and a
    ret z
    ld e, a
.row:
    ld a, [wInvOr]
    and a
    ld a, [hl]
    jr nz, .or
    xor d
    jr .put
.or:
    or d
.put:
    ld [hl+], a
    inc hl
    inc c
    ld a, c
    cp SPLIT_Y
    jr nz, .samehalf
    push de
    ld de, 1 - COL_BYTES
    add hl, de
    pop de
.samehalf:
    cp SCREEN_H
    jr nc, .nextcolumn
    dec e
    jr nz, .row
.nextcolumn:
    ld a, [wInvLast]
    ld b, a
    ld a, [wInvCol]
    cp b
    ret z
    inc a
    ld [wInvCol], a
    jr .column

; Present: show wBuffer: draw it on the screen not shown, then show that.
Present:
    call CopyToHidden
    jp Flip

; PresentList: show a list (nothing is drawn ahead for them): on the
; original Game Boy, straight onto the plane shown, as that is quicker.
PresentList:
    ldh a, [hIsCGB]
    and a
    jr nz, Present
    ld hl, wBuffer
    ldh a, [hFront]
    jp PresentPlane


; PresentDMG: on the original Game Boy, copy the copy at hl to the plane
; of the tiles not shown (the top half's bytes, then the bottom half's), a
; tile (8 rows) at the start of each HBlank. From there to the next line's
; mode 3 is 71 M-cycles; the 8 rows take at most 63. Drawing ahead, it
; stops (hStopped) for keys.
PresentDMG:
    ldh a, [hFront]
    xor 1
; PresentPlane: the same, to plane a.
PresentPlane:
    ld e, a
    ld d, HIGH(VRAM_TOP)    ; (LOW(VRAM_TOP) is 0)
    push hl
    push af
    call .half
    pop af
    pop hl
    inc hl
    or LOW(VRAM_LOW)
    ld e, a
    ld d, HIGH(VRAM_LOW)
.half:
    ld b, SCREEN_TILES
    ldh a, [rLCDC]
    bit 7, a
    jr z, .off
.tile:
    ldh a, [hPreparing]
    and a
    jr z, .copy
    ldh a, [hStopped]
    and a
    ret nz
    ldh a, [hStopFor]
    ld c, a
    ldh a, [hQueuedKeys]
    and c
    jr z, .copy
    ld a, 1
    ldh [hStopped], a
    ret
.copy:
    ; Mode 3, interrupts allowed (the switch at line 71 waits for its
    ; HBlank), then the start of mode 0 with them held off.
.mode3:
    ldh a, [rSTAT]
    and 3
    cp 3
    jr nz, .mode3
    di
.mode0:
    ldh a, [rSTAT]
    and 3
    jr nz, .mode0
REPT 7
    ld a, [hl+]             ; a tile is 16 bytes, aligned: no carries
    ld [de], a
    inc l
    inc e
    inc e
ENDR
    ld a, [hl+]
    ld [de], a
    ei
    inc hl
    inc de
    inc de
    dec b
    jr nz, .tile
    ret
.off:                       ; the LCD is off (at the start): no waiting
    ld c, 8
.row:
    ld a, [hl+]
    ld [de], a
    inc hl
    inc de
    inc de
    dec c
    jr nz, .row
    dec b
    jr nz, .off
    ret

; CopyToHidden: copy wBuffer to the screen not shown.
CopyToHidden:
    ld hl, wBuffer
; CopyHidden: copy the copy at hl to the screen not shown (on a Game Boy
; Color by DMA).
CopyHidden:
    ldh a, [hIsCGB]
    and a
    jp z, PresentDMG
    ld de, VRAM_SECOND
    ldh a, [hFront]
    and a
    jr z, .second
    ld de, VRAM_TOP
.second:
    ld a, 128
    call Dma
    ld a, BUFFER_LEN / 16 - 128
    jp Dma

; Flip: show the other screen from the next frame (waiting for it).
Flip:
    ldh a, [hFront]
    xor 1
    ldh [hFront], a
    ldh a, [hIsCGB]
    and a
    jr nz, .cgb
    call SetBgp
    ldh a, [rLCDC]
    bit 7, a
    jp nz, WaitVBlank
    ldh a, [hBGP]           ; (the LCD is off)
    ldh [rBGP], a
    ret
.cgb:
    ldh a, [hFront]
    and a
    ld a, LCDC_TOP
    jr z, .shown
    ld a, LCDC_SECOND
.shown:
    ldh [hLCDC], a          ; for the vertical blank to set
    ldh a, [rLCDC]
    bit 7, a
    ret z                   ; (the LCD is off: Start sets it)
    jp WaitVBlank

; Dma: copy a × 16 bytes (1-128) from hl to VRAM at de; hl and de move on.
; With the LCD on, a block in each HBlank (the CPU waits for the end);
; with it off, all at once.
Dma:
    ld b, a
    ld a, h
    ldh [rHDMA1], a
    ld a, l
    ldh [rHDMA2], a
    ld a, d
    ldh [rHDMA3], a
    ld a, e
    ldh [rHDMA4], a
    ld a, b
    swap a
    ld c, a
    and $F0
    add l
    ld l, a
    ld a, c
    and $0F
    adc h
    ld h, a
    ld a, c
    and $F0
    add e
    ld e, a
    ld a, c
    and $0F
    adc d
    ld d, a
    dec b
    ldh a, [rLCDC]
    bit 7, a
    ld a, b
    jr z, .now
    or $80
    ldh [rHDMA5], a
.wait:
    ldh a, [rHDMA5]
    bit 7, a
    jr z, .wait
    ret
.now:
    ldh [rHDMA5], a
    ret

; ---- Links

; SpanStart: a link (number de) starts at the pen.
SpanStart:
    push de
    call SpanEnd
    pop de
    ld a, e
    ld [wSpanId], a
    ld a, d
    ld [wSpanId + 1], a
    call PenAt
    ld [wSpanX0], a
    ld a, 1
    ld [wSpanOpen], a
    ret

; PenAt: a = the pen's x on the screen (at most SCREEN_W).
PenAt:
    ld a, [wPenOffset]
    ld b, a
    ld a, [wPenX]
    add b
    jr c, .edge
    cp SCREEN_W
    ret c
.edge:
    ld a, SCREEN_W
    ret

; SpanEnd: the link open in this line, if any, ends at the pen: it is
; underlined, counted, and noted as the last (and the chosen, if it is).
SpanEnd:
    ld a, [wSpanOpen]
    and a
    ret z
    xor a
    ld [wSpanOpen], a
    call PenAt
    ld c, a                 ; x1: at least 2 past x0, within the screen
    ld a, [wSpanX0]
    ld b, a
    ld a, c                 ; (right to left, the end is left of the start)
    cp b
    jr nc, .ordered
    ld c, b
    ld b, a
.ordered:
    ld a, b
    cp SCREEN_W
    ret nc                  ; off the screen
    ld a, c
    sub b
    cp 2
    jr nc, .wide
    ld a, b
    add 2
    cp SCREEN_W + 1
    jr c, .x1
    ld a, SCREEN_W
.x1:
    ld c, a
.wide:
    ld a, [wPenY]
    ld [wLastY], a
    ld a, b
    ld [wLastX0], a
    ld [wInvX0], a
    ld a, c
    ld [wLastX1], a
    ld [wInvX1], a
    ld a, [wSpanId]
    ld [wLastId], a
    ld a, [wSpanId + 1]
    ld [wLastId + 1], a
    ld a, [wCursor]
    and a
    jr z, .count
    ld a, [wCursorLink]
    ld b, a
    ld a, [wLinkCount]
    cp b
    call z, ChooseLast
.count:
    ld a, [wLinkCount]
    inc a
    jr z, .underline        ; (255 at most)
    ld [wLinkCount], a
.underline:
    ld a, [wPenY]
    ld b, a
    ld a, [wUnderline]
    add b
    ld [wInvY], a
    ld a, 1
    ld [wInvH], a
    ld [wInvOr], a
    call Invert
    xor a
    ld [wInvOr], a
    ret

; ChooseLast: the last link drawn is the chosen one.
ChooseLast:
    ld hl, wChosenY
    ld de, wLastY
    ld bc, 5
    jp Copy

; ShowCursor: after the text's lines, while choosing a link: the chosen one
; light on dark (the last, if the chosen is past it), or no more choosing
; if there are none.
ShowCursor:
    ld a, [wCursor]
    and a
    ret z
    ld a, [wLinkCount]
    and a
    jr z, .none
    ld b, a
    ld a, [wCursorLink]
    cp b
    jr c, .chosen
    ld a, b
    dec a
    ld [wCursorLink], a
    call ChooseLast
.chosen:
    ld a, [wChosenX0]
    ld [wInvX0], a
    ld a, [wChosenX1]
    ld [wInvX1], a
    ld a, [wChosenY]
    ld [wInvY], a
    ld a, [wLineHeight]
    ld [wInvH], a
    jp Invert
.none:
    xor a
    ld [wCursor], a
    ret

; CursorKeys: while choosing a link: Down and Right the next, Up and Left
; the one before (past the last or first, a line on), A follows, B stops.
CursorKeys:
    ld a, [wKeys]
    bit KEY_B, a
    jr z, .notb
    xor a
    ld [wCursor], a
    jp SetDirty
.notb:
    bit KEY_A, a
    jp nz, Follow
    and (1 << KEY_DOWN) | (1 << KEY_RIGHT)
    jr z, .notnext
    ld a, [wLinkCount]
    ld b, a
    ld a, [wCursorLink]
    inc a
    cp b
    jr nc, .down
    ld [wCursorLink], a
    jp SetDirty
.down:
    ld hl, wTmp32
    ld a, 1
    call Byte32
    ld hl, wTarget
    ld de, wTop
    call Copy4
    ld hl, wTarget
    ld de, wTmp32
    call Add32
    jp GoTarget
.notnext:
    ld a, [wKeys]
    and (1 << KEY_UP) | (1 << KEY_LEFT)
    ret z
    ld a, [wCursorLink]
    and a
    jr z, .up
    dec a
    ld [wCursorLink], a
    jp SetDirty
.up:
    ld hl, wTop
    ld a, [hl+]
    or [hl]
    inc hl
    or [hl]
    inc hl
    or [hl]
    ret z                   ; at the top
    ld hl, wTmp32
    ld a, 1
    call Byte32
    ld hl, wTarget
    ld de, wTop
    call Copy4
    ld hl, wTarget
    ld de, wTmp32
    call Sub32
    ld a, $FF               ; the last link, once drawn
    ld [wCursorLink], a
    jp GoTarget

; Follow: go to the chosen link's target, from the link table (4096 to a
; bank), remembering where we were for B.
Follow:
    ld a, [wChosenId]
    ld l, a
    ld a, [wChosenId + 1]
    ld h, a
    ld a, [H_LINK_COUNT]    ; a number the table has
    sub l
    ld c, a
    ld a, [H_LINK_COUNT + 1]
    sbc h
    ret c
    or c
    ret z
    ld a, h
    swap a
    and $0F
    ld e, a
    ld d, 0
    push hl
    ld a, [H_LINK_BANK]
    add e
    ld e, a
    ld a, [H_LINK_BANK + 1]
    adc d
    ld d, a
    call SwitchBank
    pop hl
    ld a, h
    and $0F
    ld h, a
    add hl, hl
    add hl, hl
    ld de, $4000
    add hl, de
    ld d, h
    ld e, l
    ld hl, wTarget
    call Copy4
    ld hl, wTarget
    ld de, wTotal
    call Cmp32
    ret nc                  ; no such line (a missing target)
    call PushHistory
    xor a
    ld [wCursor], a
    call SetDirty
    jp GoTarget

; PushHistory: remember the top line for B (dropping the oldest if full).
PushHistory:
    ld a, [wHistoryLen]
    cp HISTORY_LEN
    jr c, .room
    ld hl, wHistory
    ld de, wHistory + 4
    ld bc, 4 * (HISTORY_LEN - 1)
    call Copy
    ld a, HISTORY_LEN - 1
    ld [wHistoryLen], a
.room:
    add a
    add a
    ld e, a
    ld d, 0
    ld hl, wHistory
    add hl, de
    ld de, wTop
    call Copy4
    ld hl, wHistoryLen
    inc [hl]
    ret

; Back: B, to where the last link, bookmark or index was followed from.
Back:
    ld a, [wHistoryLen]
    and a
    ret z
    dec a
    ld [wHistoryLen], a
    add a
    add a
    ld e, a
    ld d, 0
    ld hl, wHistory
    add hl, de
    ld d, h
    ld e, l
    ld hl, wTarget
    call Copy4
    jp GoTarget

; ---- Splash screens

; ClearVram: clear VRAM (both banks on a Game Boy Color), the LCD off.
ClearVram:
    ld hl, $8000
    ld bc, $2000
    xor a
    call Fill
    ldh a, [hIsCGB]
    and a
    ret z
    ld a, 1
    ldh [rVBK], a
    ld hl, $8000
    ld bc, $2000
    xor a
    call Fill
    xor a
    ldh [rVBK], a
    ret

; LcdOff: turn the LCD off, if it is on: the vertical blank's interrupt
; sets LCDC from hLCDC, so that does it.
LcdOff:
    ldh a, [rLCDC]
    bit 7, a
    ret z
    xor a
    ldh [hLCDC], a
.wait:
    ldh a, [rLCDC]
    bit 7, a
    jr nz, .wait
    ret

; LoadSplash: show splash screen wSplash all at once, loaded with the LCD
; off, and start its time. Its 360 tiles have two bits a pixel: on the
; original Game Boy they take the text's tiles (both planes) and four
; greys; on a Game Boy Color the top half's take bank 0, the bottom half's
; bank 1, with a palette of greys.
LoadSplash:
    call LcdOff
    ld a, 1
    ld [wSplashMode], a
    ld a, [wSplash]         ; bank + n / 2, two to a bank
    srl a
    ld e, a
    ld d, 0
    ld hl, H_SPLASH_BANK
    ld a, [hl+]
    add e
    ld e, a
    ld a, [hl]
    adc d
    ld d, a
    call SwitchBank
    ld hl, $4000
    ld a, [wSplash]
    and 1
    jr z, .first
    ld hl, $4000 + SPLASH_LEN
.first:
    xor a
    ldh [hTimeUp], a
    ld a, [hl+]
    ldh [hTimer], a
    ld a, [hl]
    ldh [hTimer + 1], a
    ld de, 15
    add hl, de              ; the tiles
    ldh a, [hIsCGB]
    and a
    jr nz, .cgb
    ld d, h
    ld e, l
    ld hl, VRAM_TOP
    ld bc, SCREEN_TILES * 16
    call Copy
    ld hl, VRAM_LOW
    ld bc, SCREEN_TILES * 16
    call Copy
    ld a, %11100100         ; white, light, dark, black
    ldh [rBGP], a
    ldh [hBGP], a
    jr .on
.cgb:
    ld de, VRAM_TOP
    ld a, 128
    call Dma
    ld a, SCREEN_TILES - 128
    call Dma
    ld a, 1
    ldh [rVBK], a
    ld de, VRAM_TOP
    ld a, 128
    call Dma
    ld a, SCREEN_TILES - 128
    call Dma
    ld hl, $9800            ; palette 2; the bottom half's tiles in bank 1
    ld bc, 9 * 32
    ld a, 2
    call Fill
    ld bc, 9 * 32
    ld a, 2 | 8
    call Fill
    xor a
    ldh [rVBK], a
    ld a, $80 | 16          ; palette 2
    ldh [rBCPS], a
    ld hl, Greys
    ld b, 8
.grey:
    ld a, [hl+]
    ldh [rBCPD], a
    dec b
    jr nz, .grey
.on:
    xor a
    ldh [hFront], a
    ld a, LCDC_TOP
    ldh [hLCDC], a
    ldh [rLCDC], a
    ret

Greys:
    rgb 255, 255, 255
    rgb 168, 168, 168
    rgb 84, 84, 84
    rgb 0, 0, 0

; LeaveSplash: back to the text's layout, the LCD left off for the caller
; to draw the screen and turn it on.
LeaveSplash:
    call LcdOff
    xor a
    ld [wSplashMode], a
    ldh [hReady], a
    ldh [hTimer], a
    ldh [hTimer + 1], a
    ldh [hTimeUp], a
    ldh [hFront], a
    call ClearVram
    call InitMap
    call ApplyScheme
    ld a, LCDC_TOP
    ldh [hLCDC], a
    ret

; NextSplash: on to the next splash screen, or the cover after the last.
NextSplash:
    ld a, [wSplash]
    inc a
    ld b, a
    ld a, [H_SPLASH_COUNT]
    cp b
    jr z, .cover
    jr c, .cover
    ld a, b
    ld [wSplash], a
    jp SetDirty
.cover:
    ld a, SCREEN_COVER
    ld [wScreen], a
    jp SetDirty

; SplashTime: when a splash screen's time is up, the next.
SplashTime:
    ldh a, [hTimeUp]
    and a
    ret z
    xor a
    ldh [hTimeUp], a
    ld a, [wScreen]
    cp SCREEN_SPLASH
    ret nz
    jr NextSplash

; ---- Bookmarks and settings

; LoadIndex: the book's index line (`~i`), if it has one.
LoadIndex:
    ld hl, wIndex
    ld de, H_INDEX
    call Copy4
    ld hl, wIndex
    ld a, [hl+]
    or [hl]
    inc hl
    or [hl]
    inc hl
    or [hl]
    ret z
    ld hl, wPct
    ld a, 1
    call Byte32
    ld hl, wIndex
    ld de, wPct
    call Sub32
    ld hl, wIndex
    ld de, wTotal
    call Cmp32
    ret nc                  ; past the end
    ld a, 1
    ld [wHasIndex], a
    ret

; OpenMenu: show list a (SCREEN_MARKS or SCREEN_SETTINGS) from its top.
OpenMenu:
    ld [wScreen], a
    xor a
    ld [wCursor], a
    ld [wSel], a
    ld [wSelTop], a
    ld [wNote], a
    ld [wNote + 1], a
    jp SetDirty

CloseMenu:
    ld a, SCREEN_TEXT
    ld [wScreen], a
    jp SetDirty

; SetNote: show the message at hl in the bottom bar.
SetNote:
    ld a, l
    ld [wNote], a
    ld a, h
    ld [wNote + 1], a
    jp SetDirty

; Choose: Up and Down (in wKeys) move wSel among wRowCount rows. Carry if
; only the highlight need move; a note shown goes, redrawing the list.
Choose:
    ld a, [wSel]
    ld [wOldSel], a
    ld a, [wKeys]
    ld b, a
    and (1 << KEY_UP) | (1 << KEY_DOWN)
    ret z
    bit KEY_DOWN, b
    jr z, .notdown
    ld a, [wRowCount]
    ld c, a
    ld a, [wSel]
    inc a
    cp c
    jr nc, .notdown
    ld [wSel], a
.notdown:
    bit KEY_UP, b
    jr z, .notup
    ld a, [wSel]
    and a
    jr z, .notup
    dec a
    ld [wSel], a
.notup:
    ld a, [wNote]
    ld c, a
    ld a, [wNote + 1]
    or c
    jr z, .nonote
    xor a
    ld [wNote], a
    ld [wNote + 1], a
    call SetDirty
    and a
    ret
.nonote:
    ld a, [wOldSel]
    ld c, a
    ld a, [wSel]
    cp c
    ret z                   ; no carry: nothing moved
    scf
    ret

; MenuLayout: the lists' bar height and how many rows of text fit
; between their bars.
MenuLayout:
    ld a, [wLineHeight]
    cp 17
    jr c, .bar
    ld a, 16
.bar:
    add 2
    ld [wMenuBar], a
    add a
    add 2                   ; a gap below the top bar
    ld b, a
    ld a, SCREEN_H
    sub b
    ld b, a
    ld a, [wLineHeight]
    ld c, a
    ld d, 0
.div:
    ld a, b
    sub c
    jr c, .divided
    ld b, a
    inc d
    jr .div
.divided:
    ld a, d
    and a
    jr nz, .some
    inc a
.some:
    ld [wRowsShown], a
    ret

; ScrollToSel: keep the chosen row among those shown, and no empty rows
; below the last while there are rows above.
ScrollToSel:
    ld a, [wSel]
    ld b, a
    ld a, [wSelTop]
    cp b
    jr c, .below
    jr z, .below
    ld a, b                 ; above the first shown
    ld [wSelTop], a
    jr .fill
.below:
    ld c, a
    ld a, [wRowsShown]
    add c
    ld c, a
    ld a, b
    cp c
    jr c, .fill
    inc a                   ; past the last: sel + 1 - rows
    ld b, a
    ld a, [wRowsShown]
    ld c, a
    ld a, b
    sub c
    ld [wSelTop], a
.fill:
    ld a, [wRowsShown]
    ld c, a
    ld a, [wRowCount]
    sub c
    jr nc, .max
    xor a
.max:
    ld c, a
    ld a, [wSelTop]
    cp c
    ret c
    ld a, c
    ld [wSelTop], a
    ret

; RowY: a = the top line of row a of those shown (below the bar and a
; gap, a line height each). Keeps de.
RowY:
    ld b, a
    inc b
    ld a, [wLineHeight]
    ld c, a
    ld a, [wMenuBar]
    add 2
.mul:
    dec b
    ret z
    add c
    jr .mul

; MoveHighlight: unmark row wOldSel and mark row wSel (both shown).
MoveHighlight:
    ld a, [wOldSel]
    call InvertRow
    ld a, [wSel]
InvertRow:
    ld b, a
    ld a, [wSelTop]
    ld c, a
    ld a, b
    sub c
    call RowY
    ld [wInvY], a
    ld a, [wLineHeight]
    ld [wInvH], a
    xor a
    ld [wInvX0], a
    ld a, SCREEN_W
    ld [wInvX1], a
    jp Invert

; MenuBar: a bar at line a, light on dark: the text at hl on the left and
; at de (unless 0) on the right.
MenuBar:
    ld [wInvY], a
    inc a
    ld [wPenY], a
    ld a, 3
    ld [wPenX], a
    push de
    call DrawText
    pop hl
    ld a, h
    or l
    jr z, .invert
    push hl
    call TextWidth
    ld b, a
    ld a, SCREEN_W - 3
    sub b
    ld [wPenX], a
    pop hl
    call DrawText
.invert:
    ld a, [wMenuBar]
    ld [wInvH], a
    xor a
    ld [wInvX0], a
    ld a, SCREEN_W
    ld [wInvX1], a
    jp Invert

; BottomBar: the bar at the bottom: the note if there is one, else the
; text at hl.
BottomBar:
    ld a, [wNote]
    ld e, a
    ld a, [wNote + 1]
    ld d, a
    or e
    jr z, .hint
    ld h, d
    ld l, e
.hint:
    ld a, [wMenuBar]
    ld b, a
    ld a, SCREEN_H
    sub b
    ld de, 0
    jr MenuBar

; AppendText: copy the text at de, with its 0, to hl.
AppendText:
    ld a, [de]
    ld [hl+], a
    inc de
    and a
    jr nz, AppendText
    ret

; Pick: hl = entry a of the table of addresses at hl.
Pick:
    add a
    add l
    ld l, a
    adc h
    sub l
    ld h, a
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    ret

; -- The bookmarks list: "Go to the index" if the book has one, "Add a
; bookmark here", then the bookmarks in order.

; MarkRows: wFirstMark and wRowCount.
MarkRows:
    ld a, [wHasIndex]
    inc a
    ld [wFirstMark], a
    ld b, a
    ld a, [wMarkCount]
    add b
    ld [wRowCount], a
    ret

; RowKind: a = what row a of the list is (ROW_...), c the bookmark.
RowKind:
    ld c, a
    ld a, [wHasIndex]
    and a
    jr z, .noindex
    ld a, c
    and a
    ld a, ROW_INDEX
    ret z
    dec c
.noindex:
    ld a, c
    and a
    ld a, ROW_ADD
    ret z
    dec c
    ld a, ROW_MARK
    ret

; MarkAddress: hl = bookmark a's record in the cartridge RAM.
MarkAddress:
    ld l, a
    ld h, 0
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    ld de, SAVE_MARKS
    add hl, de
    ret

; ReadMark: wMark = bookmark a.
ReadMark:
    call MarkAddress
    ld d, h
    ld e, l
    call RamOn
    ld hl, wMark
    ld bc, MARK_LEN
    call Copy
    jp RamOff

MarksKeys:
    ld a, b
    ld [wKeys], a
    and (1 << KEY_B) | (1 << KEY_START)
    jp nz, CloseMenu
    call MarkRows
    call Choose
    jr nc, .chosen
    ; Only the highlight moves if both rows are bookmarks (the same hint)
    ; and the new one is shown.
    ld a, [wSel]
    call RowKind
    cp ROW_MARK
    jr nz, .full
    ld a, [wOldSel]
    call RowKind
    cp ROW_MARK
    jr nz, .full
    ld a, [wSelTop]
    ld b, a
    ld a, [wSel]
    sub b
    jr c, .full
    ld b, a
    ld a, [wRowsShown]
    dec a
    cp b
    jr c, .full
    ld a, [wDirty]
    and a
    jr nz, .chosen
    ld a, 2
    ld [wDirty], a
    jr .chosen
.full:
    call SetDirty
.chosen:
    ld a, [wKeys]
    bit KEY_A, a
    jr z, .nota
    ld a, [wSel]
    call RowKind
    cp ROW_ADD
    jp z, AddMark
    cp ROW_INDEX
    jr nz, .mark
    ld hl, wTarget
    ld de, wIndex
    call Copy4
    jr .remember
.mark:
    ld a, c
    call ReadMark
    ld hl, wTarget
    ld de, wMark
    call Copy4
.remember:
    call PushHistory
    call CloseMenu
    jp GoTarget
.nota:
    bit KEY_SELECT, a
    ret z
    ld a, [wSel]
    call RowKind
    cp ROW_MARK
    ret nz
    ld a, c
    jp DeleteMark

; AddMark: a bookmark at the top line, in order (or the one there chosen).
AddMark:
    call SetDirty
    xor a
    ld [wRowMark], a
.find:
    ld a, [wRowMark]
    ld b, a
    ld a, [wMarkCount]
    cp b
    jr z, .insert
    ld a, b
    call ReadMark
    ld hl, wMark
    ld de, wTop
    call Cmp32
    jr z, .already
    jr nc, .insert          ; the first after the top line
    ld hl, wRowMark
    inc [hl]
    jr .find
.already:
    call .select
    ld hl, NoteAlready
    jp SetNote
.insert:
    ld a, [wMarkCount]
    cp MAX_MARKS
    jr c, .room
    ld hl, NoteFull
    jp SetNote
.room:
    ; The record: the line, its percent, the start of its text.
    ld hl, wMark
    ld de, wTop
    call Copy4
    ld hl, wPct
    ld de, wTop
    call Copy4
    call PercentLine
    ld [wMark + 4], a
    ld hl, wTarget
    ld de, wTop
    call Copy4
    call SeekLine
    call NextLine
    jr nc, .line
    xor a
    ld [wLine], a
.line:
    call Snippet
    ; Those after it move up one, the last first.
    ld a, [wRowMark]
    ld b, a
    ld a, [wMarkCount]
    sub b
    jr z, .write
    ld l, a
    ld h, 0
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    push hl                 ; bytes
    ld a, [wMarkCount]
    call MarkAddress
    dec hl
    ld d, h
    ld e, l                 ; from the last byte
    ld bc, MARK_LEN
    add hl, bc              ; to a record on
    pop bc
    call RamOn
    call CopyBack
    call RamOff
.write:
    ld a, [wRowMark]
    call MarkAddress
    ld de, wMark
    ld bc, MARK_LEN
    call RamOn
    call Copy
    call RamOff
    ld hl, wMarkCount
    inc [hl]
    call .select
    call SaveState
    ld hl, NoteAdded
    jp SetNote
.select:
    call MarkRows
    ld a, [wFirstMark]
    ld b, a
    ld a, [wRowMark]
    add b
    ld [wSel], a
    ret

; DeleteMark: delete bookmark a.
DeleteMark:
    ld [wRowMark], a
    ld b, a
    ld a, [wMarkCount]
    dec a
    sub b
    jr z, .moved
    ld l, a                 ; those after it move down one
    ld h, 0
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    add hl, hl
    push hl                 ; bytes
    ld a, [wRowMark]
    inc a
    call MarkAddress
    push hl                 ; from
    ld a, [wRowMark]
    call MarkAddress
    pop de
    pop bc
    call RamOn
    call Copy
    call RamOff
.moved:
    ld hl, wMarkCount
    dec [hl]
    call MarkRows
    ld a, [wRowCount]
    dec a
    ld b, a
    ld a, [wSel]
    cp b
    jr c, .sel
    ld a, b
    ld [wSel], a
.sel:
    call SaveState
    ld hl, NoteDeleted
    jp SetNote

; CopyBack: bc bytes (not 0) from de to hl, from the last byte (at de and
; hl) back.
CopyBack:
    ld a, [de]
    ld [hl-], a
    dec de
    dec bc
    ld a, b
    or c
    jr nz, CopyBack
    ret

; Snippet: the start of the line in wLine, whole tokens of it, into wMark.
Snippet:
    ld hl, wLine
    ld a, [hl+]
    ld b, a                 ; bytes of the line left
    ld de, wMark + 6
    ld c, 0                 ; the snippet's length
.loop:
    ld a, b
    and a
    jr z, .done
    ld a, [hl]
    cp $04
    jr z, .link
    cp $03
    jr z, .picture
    cp $01
    jr z, .two
    cp $80
    jr z, .two
    ld a, c
    cp MARK_SNIPPET
    jr nc, .done
    ld a, [hl+]
    ld [de], a
    inc de
    inc c
    dec b
    jr .loop
.two:
    ld a, b
    cp 2
    jr c, .done
    ld a, c
    cp MARK_SNIPPET - 1
    jr nc, .done
    ld a, [hl+]
    ld [de], a
    inc de
    ld a, [hl+]
    ld [de], a
    inc de
    inc c
    inc c
    dec b
    dec b
    jr .loop
.picture:                   ; `03 nnnn s`: "Picture", if nothing before
    ld a, c
    and a
    jr nz, .done
    ld hl, TextPicture
.word:
    ld a, [hl+]
    and a
    jr z, .done
    ld [de], a
    inc de
    inc c
    jr .word
.link:                      ; left out: `04 00`, `04 01 nnnn`
    inc hl
    dec b
    jr z, .done
    ld a, [hl+]
    dec b
    and a
    jr z, .loop
    ld a, b
    cp 4
    jr c, .done
    inc hl
    inc hl
    inc hl
    inc hl
    sub 4
    ld b, a
    jr .loop
.done:
    ld a, c
    ld [wMark + 5], a
    ret

RenderMarks:
    call SelectGlyphs
    call MarkRows
    call MenuLayout
    call ScrollToSel
    xor a
    ld [wPenOffset], a
    ld hl, wNumber
    ld a, [wMarkCount]
    call WriteDigits
    ld de, TextOfMax
    call AppendText
    xor a
    ld hl, TextBookmarks
    ld de, wNumber
    call MenuBar
    xor a
    ld [wRow], a
.row:
    ld a, [wRow]
    ld b, a
    ld a, [wRowsShown]
    cp b
    jr z, .rows
    ld a, [wSelTop]
    add b
    ld c, a
    ld a, [wRowCount]
    cp c
    jr z, .rows
    ld a, c
    call DrawMarkRow
    ld hl, wRow
    inc [hl]
    jr .row
.rows:
    ld a, [wSel]
    call InvertRow
    ld a, [wSel]
    call RowKind
    ld hl, MarkHints
    call Pick
    jp BottomBar

; DrawMarkRow: row a of the list as row wRow of those shown: its text on
; the left, how far through the book on the right.
DrawMarkRow:
    call RowKind
    ld [wRowKind], a
    ld a, c
    ld [wRowMark], a
    ld a, [wRow]
    call RowY
    ld [wPenY], a
    ld a, [wRowKind]
    cp ROW_MARK
    jr nz, .line
    ld a, [wRowMark]
    call ReadMark
    ld a, [wMark + 4]
    jr .percent
.line:
    ld de, wIndex
    cp ROW_INDEX
    jr z, .at
    ld de, wTop             ; ROW_ADD
.at:
    ld hl, wPct
    call Copy4
    call PercentLine
.percent:
    ld hl, wNumber
    call WriteNumber
    ld hl, wNumber
    call TextWidth
    ld b, a
    ld a, SCREEN_W - 3
    sub b
    ld [wPenX], a
    sub 6
    ld [wTmp], a
    ld hl, wNumber
    call DrawText
    ld a, [wTmp]            ; the text stops short of it
    ld [wClip], a
    ld a, [wRowKind]
    cp ROW_MARK
    jr z, .snippet
    ld hl, MarkLabels
    call Pick
    ld a, 3
    ld [wPenX], a
    call DrawText
    jr .done
.snippet:
    ld hl, wLine
    ld de, wMark + 5
    ld a, [de]
    inc a
    ld c, a
    ld b, 0
    call Copy
    ld a, 3
    ld [wPenOffset], a
    call DrawLine
    xor a
    ld [wPenOffset], a
.done:
    ld a, $FF
    ld [wClip], a
    ret

; CopyLabel: wLine = scroll setting a's label from the book (nz), or z if
; the book has none (English: the reader's own).
CopyLabel:
    ld c, a
    ld hl, H_LABELS
    ld a, [hl]
    and a
    ret z
    inc c
.find:
    dec c
    jr z, .copy
    ld a, [hl]
    inc a
    add l
    ld l, a
    adc h
    sub l
    ld h, a
    jr .find
.copy:
    ld d, h
    ld e, l
    ld a, [hl]
    inc a
    ld c, a
    ld b, 0
    ld hl, wLine
    call Copy
    or 1
    ret

; DrawLabel: scroll setting a's label at wPenX, the pen moved past it; the
; English name from table hl if the book has no labels.
DrawLabel:
    push hl
    push af
    call CopyLabel
    jr z, .english
    pop af
    pop hl
    ld a, [wPenX]
    ld [wPenOffset], a
    call DrawLine
    ld a, [wPenOffset]
    ld b, a
    ld a, [wPenX]
    add b
    ld [wPenX], a
    xor a
    ld [wPenOffset], a
    ret
.english:
    pop af
    pop hl
    call Pick
    jp DrawText

; LabelWidth: a = the width of scroll setting a's label (as DrawLabel).
LabelWidth:
    push hl
    push af
    call CopyLabel
    jr z, .english
    pop af
    pop hl
    jp MeasureLine
.english:
    pop af
    pop hl
    call Pick
    jp TextWidth

; -- Settings: Up and Down choose, Left and Right (or A) change.

SettingsKeys:
    ld a, b
    ld [wKeys], a
    and (1 << KEY_B) | (1 << KEY_SELECT)
    jp nz, CloseMenu
    ld a, SETTINGS_ROWS
    ld [wRowCount], a
    call Choose
    call c, SetDirty
    ld a, [wKeys]
    and (1 << KEY_RIGHT) | (1 << KEY_A)
    jr z, .notright
    ld a, 1
    ld [wDown], a
    call ChangeSetting
.notright:
    ld a, [wKeys]
    bit KEY_LEFT, a
    ret z
    xor a
    ld [wDown], a
ChangeSetting:
    call SetDirty
    ld a, [wSel]
    and a
    jr nz, .notcolours
    ld a, [wDown]
    and a
    ld a, [wScheme]
    jr z, .back
    inc a
    inc a
.back:
    dec a
    and 3
    ld [wScheme], a
    jp ApplyScheme
.notcolours:
    dec a
    jr nz, .notbar
    ld a, [wBars]
    xor 1
    ld [wBars], a
    jp Layout
.notbar:
    dec a
    jp z, ChangeMode
    ld a, [wSkipCover]
    xor 1
    ld [wSkipCover], a
    ret

RenderSettings:
    call SelectGlyphs
    call MenuLayout
    xor a
    ld [wPenOffset], a
    ld hl, TextSettings
    ld de, 0
    call MenuBar
    ld a, [wLineHeight]
    cp 17
    jr c, .h
    ld a, 16
.h:
    add 6
    ld [wRowH], a
    xor a
    ld [wRow], a
.row:
    ; The row's top: below the bar, a row height each.
    ld a, [wRow]
    ld b, a
    inc b
    ld a, [wRowH]
    ld c, a
    ld a, [wMenuBar]
    add 2
.mul:
    dec b
    jr z, .y
    add c
    jr .mul
.y:
    ld [wInvY], a
    add 3
    ld [wPenY], a
    ld a, 6
    ld [wPenX], a
    ld a, [wRow]
    ld hl, SettingLabels
    call Pick
    call DrawText
    ld a, [wRow]
    cp 2
    jr nz, .text
    ld a, [wMode]           ; the scroll setting: the book's label
    ld hl, ModeLongNames
    call LabelWidth
    call .valuex
    ld a, [wMode]
    ld hl, ModeLongNames
    call DrawLabel
    jr .drawn
.text:
    call SettingValue
    push hl
    call TextWidth
    call .valuex
    pop hl
    call DrawText
.drawn:
    ld a, [wSel]
    ld b, a
    ld a, [wRow]
    cp b
    jr nz, .next
    ; The chosen row: < value >, dark on light.
    ld hl, TextLess
    call TextWidth
    ld b, a
    ld a, [wTmp]
    sub 4
    sub b
    ld [wPenX], a
    ld hl, TextLess
    call DrawText
    ld a, SCREEN_W - 9
    ld [wPenX], a
    ld hl, TextMore
    call DrawText
    ld a, [wRowH]
    ld [wInvH], a
    xor a
    ld [wInvX0], a
    ld a, SCREEN_W
    ld [wInvX1], a
    call Invert
.next:
    ld a, [wRow]
    inc a
    ld [wRow], a
    cp SETTINGS_ROWS
    jp nz, .row
    ld hl, TextChange
    jp BottomBar
.valuex:                    ; a value a wide ends 12 pixels from the edge
    ld b, a
    ld a, SCREEN_W - 12
    sub b
    ld [wTmp], a
    ld [wPenX], a
    ret

; SettingValue: hl = the text of setting wRow's value.
SettingValue:
    ld a, [wRow]
    and a
    jr nz, .notcolours
    ld hl, SchemeNames
    ldh a, [hIsCGB]
    and a
    jr nz, .scheme
    ld hl, SchemeNamesDMG
.scheme:
    ld a, [wScheme]
    jp Pick
.notcolours:
    dec a
    jr nz, .notbar
    ld hl, TextShown
    ld a, [wBars]
    and a
    ret nz
    ld hl, TextHidden
    ret
.notbar:
    dec a
    jr nz, .cover
    ld hl, ModeLongNames
    ld a, [wMode]
    jp Pick
.cover:
    ld hl, TextShow
    ld a, [wSkipCover]
    and a
    ret z
    ld hl, TextSkip
    ret

TextLinks: db "Links: A follow, B back", 0
TextPicture: db "Picture", 0
TextBookmarks: db "Bookmarks", 0
TextOfMax: db " of 20", 0   ; MAX_MARKS (no slash: some fonts draw '/' as '\\')
TextSettings: db "Settings", 0
TextChange: db "Left, Right: change", 0
TextLess: db "<", 0
TextMore: db ">", 0
TextShown: db "Shown", 0
TextHidden: db "Hidden", 0
TextShow: db "Show", 0
TextSkip: db "Skip", 0
NoteAdded: db "Added", 0
NoteDeleted: db "Deleted", 0
NoteAlready: db "Already marked", 0
NoteFull: db "Full: delete one first", 0

MarkLabels:
    dw .index, .add
.index: db "Go to the index", 0
.add:   db "Add a bookmark here", 0

MarkHints:
    dw .go, .add, .mark
.go:    db "A: go   B: back", 0
.add:   db "A: add   B: back", 0
.mark:  db "A: go   Select: delete", 0

SettingLabels:
    dw .colours, .bar, .scroll, .cover
.colours: db "Colours", 0
.bar:     db "Bar", 0
.scroll:  db "Scroll by", 0
.cover:   db "Opening screens", 0

SchemeNames:
    dw .ink, .white, .sepia, .night
.ink:   db "Ink", 0
.white: db "White on black", 0
.sepia: db "Sepia", 0
.night: db "Night", 0

SchemeNamesDMG:
    dw SchemeNames.ink, SchemeNames.white, .grey, SchemeNames.night
.grey:  db "Grey", 0

ModeLongNames:
    dw .line, .page, .chapter, .volume
.line:    db "Line", 0
.page:    db "Page", 0
.chapter: db "Chapter", 0
.volume:  db "Volume", 0

; ---- The save

; BuildState: the state to save, in wStateNew: "MBG2", the book (its
; checksum and line count), the top line, scroll setting, scheme, bars,
; whether to skip the cover. ("MBG1" saves, without the last, still load.)
BuildState:
    ld hl, wStateNew
    ld a, 'M'
    ld [hl+], a
    ld a, 'B'
    ld [hl+], a
    ld a, 'G'
    ld [hl+], a
    ld a, '2'
    ld [hl+], a
    call BookId
    ld de, wTop
    ld bc, 4
    call Copy
    ld a, [wMode]
    ld [hl+], a
    ld a, [wScheme]
    ld [hl+], a
    ld a, [wBars]
    ld [hl+], a
    ld a, [wSkipCover]
    ld [hl], a
    ret

; BookId: the book's checksum and the low half of its line count at hl.
BookId:
    ld a, [H_CHECKSUM]
    ld [hl+], a
    ld a, [H_CHECKSUM + 1]
    ld [hl+], a
    ld a, [wTotal]
    ld [hl+], a
    ld a, [wTotal + 1]
    ld [hl+], a
    ret

; LoadState: take back the saved state, if it is this book's. Default:
; the start, by page, ink, with the bar.
LoadState:
    ld a, MODE_PAGE
    ld [wMode], a
    ld a, 1
    ld [wBars], a
    ld a, $0A
    ld [RAM_ENABLE], a
    xor a
    ld [RAM_BANK], a
    ld hl, wStateSaved      ; and the bookmark count, wSavedCount
    ld de, SAVE_RAM
    ld bc, STATE_LEN + 1
    call Copy
    xor a
    ld [RAM_ENABLE], a
    call BuildState         ; the magic and book id to compare
    ld hl, wStateSaved
    ld de, wStateNew
    ld b, 8
.compare:
    ld a, b
    cp 8 - 3
    jr z, .version
    ld a, [de]
    cp [hl]
    ret nz
    jr .next
.version:
    ld a, [hl]
    cp '1'
    jr z, .next
    cp '2'
    ret nz
.next:
    inc hl
    inc de
    dec b
    jr nz, .compare
    ld hl, wTop
    ld de, wStateSaved + 8
    call Copy4
    ld a, [wStateSaved + 12]
    and 3
    ld [wMode], a
    call ModeAvailable
    jr nz, .mode
    ld a, MODE_PAGE
    ld [wMode], a
.mode:
    ld a, [wStateSaved + 13]
    and 3
    ld [wScheme], a
    ld a, [wStateSaved + 14]
    and 1
    ld [wBars], a
    ld a, [wStateSaved + 3]
    cp '2'
    ret nz
    ld a, [wStateSaved + 15]
    and 1
    ld [wSkipCover], a
    ld a, [wSavedCount]
    cp MAX_MARKS + 1
    ret nc
    ld [wMarkCount], a
    ret

; MaybeSave: save the state once it has stayed changed for a while.
MaybeSave:
    call BuildState
    ld hl, wStateSaved
    ld de, wStateNew
    ld b, STATE_LEN
.compare:
    ld a, [de]
    cp [hl]
    jr nz, .changed
    inc hl
    inc de
    dec b
    jr nz, .compare
    xor a
    ld [wUnsavedFor], a
    ret
.changed:
    ld a, [wUnsavedFor]
    inc a
    ld [wUnsavedFor], a
    cp SAVE_DELAY
    ret c                   ; on into SaveState

; SaveState: save the state now, with the bookmark count.
SaveState:
    call BuildState
    xor a
    ld [wUnsavedFor], a
    ld hl, wStateSaved
    ld de, wStateNew
    ld bc, STATE_LEN
    call Copy
    call RamOn
    ld hl, SAVE_RAM
    ld de, wStateSaved
    ld bc, STATE_LEN
    call Copy
    ld a, [wMarkCount]      ; at SAVE_COUNT
    ld [hl], a
    jp RamOff

RamOn:
    ld a, $0A
    ld [RAM_ENABLE], a
    xor a
    ld [RAM_BANK], a
    ret

RamOff:
    xor a
    ld [RAM_ENABLE], a
    ret

; Byte v shifted right by s (page 2s) and the bits shifted out, at the
; left of the next byte (page 2s + 1).
SECTION "shift tables", ROM0, ALIGN[8]
ShiftTables:
FOR S, 8
    FOR V, 256
        db V >> S
    ENDR
    FOR V, 256
        db (V << (8 - S)) & $FF
    ENDR
ENDR

SECTION "column bases", ROM0, ALIGN[6]
ColumnBase:
FOR COL, COLUMNS
    dw wBuffer + COL * COL_BYTES
ENDR

; ---- Memory

SECTION "buffer", WRAM0[$C000]
wBuffer: ds BUFFER_LEN
wLine: ds 256
wGlyphInfo: ds 4 * GLYPHS
wGlyphAdvance: ds GLYPHS

SECTION "previous buffer", WRAM0, ALIGN[4] ; (DMA)
wPrevBuffer: ds BUFFER_LEN

SECTION "variables", WRAM0
wTextBank: ds 2
wGlyphBank: ds 2
wTotal: ds 4
wTop: ds 4
wLastTop: ds 4
wTarget: ds 4
wFirst: ds 4
wEnd: ds 4
wTmp32: ds 4
wAcc: ds 4
wDiv: ds 4
wTmp: ds 2
wFontHeight: ds 1
wGlyphRows: ds 1
wLineHeight: ds 1
wBarHeight: ds 1
wBarTop: ds 1
wBarMode: ds 1
wLinesOnScreen: ds 1
wCount: ds 1
wMode: ds 1
wScheme: ds 1
wBars: ds 1
wMarks: ds 1
wScreen: ds 1
wDirty: ds 1
wDown: ds 1
wFlag: ds 1
wKeys: ds 1
wHeld: ds 1
wPressed: ds 1              ; ReadKeys's (in the interrupts)
wTaken: ds 1                ; TakeKey's, for HandleKeys
wHeldFor: ds 1
wRecBank: ds 2
wRecPtr: ds 2
wTitles: ds 1
wIterBank: ds 2
wIterRec: ds 2
wIterPtr: ds 2
wIterLeft: ds 1
wPenX: ds 1
wPenY: ds 1
wPenOffset: ds 1
wScanTop: ds 1
wScanRow: ds 1
wScanLast: ds 1
wSelStart: ds 1
wSelEnd: ds 1
wInvX0: ds 1
wInvX1: ds 1
wInvY: ds 1
wInvH: ds 1
wInvCol: ds 1
wInvLast: ds 1
wNumber: ds 6
wStateNew: ds STATE_LEN
wStateSaved: ds STATE_LEN
wSavedCount: ds 1           ; follows wStateSaved (LoadState)
wUnsavedFor: ds 1
wSavedTop: ds 4
wSavedScreen: ds 1
wReadyTop: ds 4
wReadyMode: ds 1
wReadyBars: ds 1
wPrevTop: ds 4              ; what wPrevBuffer has (PreparePrev)
wPrevMode: ds 1
wPrevBars: ds 1
wPct: ds 4
wClip: ds 1                 ; DrawGlyph draws glyphs ending by this x
wSkipCover: ds 1
wIndex: ds 4
wHasIndex: ds 1
wHistory: ds 4 * HISTORY_LEN ; top lines B goes back to, the last last
wHistoryLen: ds 1
wCursor: ds 1               ; choosing a link (A)
wCursorLink: ds 1           ; ... the chosen one, of those on screen
wLinkCount: ds 1            ; links on screen (each line's part counts)
wSpanOpen: ds 1             ; DrawLine is in a link ...
wSpanX0: ds 1               ; ... from here
wSpanId: ds 2               ; ... of this number
wLastY: ds 1                ; the last link drawn: its line, x0, x1, number
wLastX0: ds 1
wLastX1: ds 1
wLastId: ds 2
wChosenY: ds 1              ; the chosen one, likewise
wChosenX0: ds 1
wChosenX1: ds 1
wChosenId: ds 2
wUnderline: ds 1            ; links' underline: rows below a line's top
wInvOr: ds 1                ; Invert sets the pixels instead
wMarkCount: ds 1
wMark: ds MARK_LEN
wSel: ds 1                  ; a list's chosen row
wOldSel: ds 1
wSelTop: ds 1               ; ... and its first row shown
wRowCount: ds 1
wRowsShown: ds 1
wFirstMark: ds 1            ; rows before the bookmarks
wRow: ds 1
wRowKind: ds 1
wRowMark: ds 1
wRowH: ds 1
wMenuBar: ds 1
wNote: ds 2                 ; a message for the bottom bar, or 0
wSplash: ds 1
wSplashMode: ds 1           ; VRAM holds a splash screen
wLoBank: ds 2               ; FindBank's
wHiBank: ds 2

SECTION "hram", HRAM
hVBlank: ds 1
hIsCGB: ds 1
hLCDC: ds 1                 ; LCDC for each frame's start
hFront: ds 1                ; the screen shown (0: the first; DMG: plane)
hBGP: ds 1                  ; BGP for each frame's start
hPrevReady: ds 1            ; what PreparePrev has drawn (READY...)
hQueue: ds QUEUE_LEN        ; keys pressed, for the main loop
hQueueIn: ds 1
hQueueOut: ds 1
hQueuedKeys: ds 1           ; the keys in the queue, ORed
hPreparing: ds 1            ; Render is drawing ahead
hStopFor: ds 1              ; ... and stops for these keys
hStopped: ds 1              ; ... and has
hReady: ds 1                ; GBC: what Prepare has drawn (READY...)
hPage: ds 1                 ; DrawGlyph's
hTable: ds 1
hAdvance: ds 1
hCol: ds 1
hRows: ds 1
hRows2: ds 1
hOr0: ds 1
hOr1: ds 1
hSrc: ds 2
hBase: ds 2
hRowOff: ds 1
hEntry: ds 2
hEntryFast: ds 2
hSpan: ds 1
hFirst2: ds 1
hLineY: ds 1                ; the line DrawGlyph last set up for
hLineOff: ds 1
hStrip: ds 1                ; DrawStrip's
hPicBank: ds 2
hPicSrc: ds 2
hPicCol: ds 1
hPicCols: ds 1
hPicHeight: ds 2
hPicRows: ds 1
hPicRest: ds 1
hDst: ds 2
hTimer: ds 2                ; frames left of a splash screen (0: none)
hTimeUp: ds 1
