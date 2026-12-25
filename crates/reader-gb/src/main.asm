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
; bytes. Pages are drawn into a copy in WRAM (one bit a pixel: only the first
; bitplane is used), then copied to VRAM while the LCD allows it.

; ---- Hardware

DEF rP1    EQU $FF00
DEF rIF    EQU $FF0F
DEF rLCDC  EQU $FF40
DEF rSTAT  EQU $FF41
DEF rLY    EQU $FF44
DEF rLYC   EQU $FF45
DEF rBGP   EQU $FF47
DEF rKEY1  EQU $FF4D
DEF rVBK   EQU $FF4F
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
DEF SCREEN_W EQU 160
DEF SCREEN_H EQU 144
DEF SPLIT_Y EQU 72          ; first line of the bottom half
DEF COLUMNS EQU 20
DEF HALF EQU COLUMNS * SPLIT_Y ; bytes of the bitmap for each half
DEF VRAM_TOP EQU $8000
DEF VRAM_LOW EQU $8CC0      ; signed tile -52
DEF LOW_TILE_BIAS EQU 52

; ---- The book (header fields the builder writes)

DEF H_FONT_HEIGHT EQU $0151
DEF H_LINE_HEIGHT EQU $0152
DEF H_TEXT_BANK EQU $0153
DEF H_GLYPH_BANK EQU $0155
DEF H_LINES EQU $015C
DEF H_CHECKSUM EQU $014E

DEF RECORD_LEN EQU 14       ; a sector record
DEF REC_OFFSET EQU 2
DEF REC_LINES EQU 6
DEF REC_FLAGS EQU 9         ; high byte of the chapter field
DEF REC_FIRST EQU 10
DEF FLAG_CHAPTER EQU $80
DEF FLAG_VOLUME EQU $40

DEF SCREEN_COVER EQU 0
DEF SCREEN_TEXT EQU 1

DEF MODE_LINE EQU 0
DEF MODE_PAGE EQU 1
DEF MODE_CHAPTER EQU 2
DEF MODE_VOLUME EQU 3

DEF STATE_LEN EQU 16
DEF SAVE_DELAY EQU 90       ; frames after a change before it is saved
DEF REPEAT_DELAY EQU 18     ; frames before Up and Down repeat
DEF REPEAT_EVERY EQU 4

; ---- Vectors and header

SECTION "vblank", ROM0[$0040]
    jp VBlank

SECTION "stat", ROM0[$0048]
    jp Stat

SECTION "entry", ROM0[$0100]
    nop
    jp Start
    ds $0150 - @, 0         ; the cartridge header (rgbfix, the builder)
    ds 16, 0                ; the book's fields (the builder)
Marker:                     ; at $0160: tells the builder this is ours
    db "makebook-rs gb 1"

; ---- Interrupts

SECTION "interrupts", ROM0

VBlank:
    push af
    ld a, LCDC_TOP
    ldh [rLCDC], a
    ld a, 1
    ldh [hVBlank], a
    pop af
    reti

; At line 71: switch the tile data area in its HBlank, for line 72 on.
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

    ; Clear VRAM (both banks on a Game Boy Color) and WRAM.
    ld hl, $8000
    ld bc, $2000
    xor a
    call Fill
    ldh a, [hIsCGB]
    and a
    jr z, .vram
    ld a, 1
    ldh [rVBK], a
    ld hl, $8000
    ld bc, $2000
    xor a
    call Fill
    xor a
    ldh [rVBK], a
.vram:
    ld hl, $C000
    ld bc, $1F00
    xor a
    call Fill
    xor a
    ldh [hVBlank], a

    call InitMap
    call LoadHeader
    call ScanMarks
    call LoadState
    call Layout
    call ApplyScheme

    ld a, SCREEN_COVER
    ld [wScreen], a
    call Render
    call Present            ; the LCD is off: no waiting

    ld a, SPLIT_Y - 1
    ldh [rLYC], a
    ld a, $40               ; LYC interrupt
    ldh [rSTAT], a
    ld a, LCDC_TOP
    ldh [rLCDC], a
    xor a
    ldh [rIF], a
    ld a, %00000011         ; VBlank, STAT
    ldh [rIE], a
    ei

MainLoop:
    call WaitVBlank
    call ReadKeys
    call HandleKeys
    ld a, [wDirty]
    and a
    jr z, .drawn
    xor a
    ld [wDirty], a
    call Render
    call Present
.drawn:
    call MaybeSave
    jr MainLoop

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
; half, column * 9 + row - 9 - 52 (signed) in the bottom half.
InitMap:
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

; SeekLine: set the line reader to line wTarget.
SeekLine:
    call RecFirst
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
    ld a, [wPressed]
    and a
    ret z
    ld b, a
    ld a, [wScreen]
    cp SCREEN_COVER
    jr nz, .text
    ld a, SCREEN_TEXT
    ld [wScreen], a
    jp SetDirty
.text:
    ld a, b
    ld [wKeys], a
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
    ld a, [wScheme]
    inc a
    and 3
    ld [wScheme], a
    call ApplyScheme
.nota:
    ld a, [wKeys]
    bit KEY_B, a
    ret z
    ld a, [wBars]
    xor 1
    ld [wBars], a
    call Layout
    jp SetDirty

; ---- Colours

; ApplyScheme: the palette of colour scheme wScheme (ink, white on black,
; sepia, night), at a vertical blank.
ApplyScheme:
    ldh a, [rLCDC]
    bit 7, a
    call nz, WaitVBlank
    ld a, [wScheme]
    and 3
    ld e, a
    ld d, 0
    ld hl, DmgSchemes
    add hl, de
    ld a, [hl]
    ldh [rBGP], a
    ldh a, [hIsCGB]
    and a
    ret z
    ld a, e
    add a
    add a                   ; 4 bytes a scheme
    ld e, a
    ld hl, CgbSchemes
    add hl, de
    ld a, $80               ; palette 0, colour 0, then on
    ldh [rBCPS], a
    ld b, 4
.loop:
    ld a, [hl+]
    ldh [rBCPD], a
    dec b
    jr nz, .loop
    ret

; Shades of colours 0 (paper) and 1 (ink): BGP's bits 1-0 and 3-2.
DmgSchemes:
    db (3 << 2) | 0         ; black on white
    db (0 << 2) | 3         ; white on black
    db (3 << 2) | 1         ; black on light grey
    db (1 << 2) | 3         ; light grey on black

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
    ld hl, wBuffer
    ld bc, 2 * HALF
    xor a
    call Fill
    xor a
    ld [wPenOffset], a
    ld a, [wScreen]
    cp SCREEN_COVER
    jp z, RenderCover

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
.line:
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
.mode:
    ld a, [wBarMode]
    call ModeAvailable
    jr z, .nextmode
    ld a, [wPenX]
    ld [wTmp], a
    ld a, [wBarMode]
    add a
    ld e, a
    ld d, 0
    ld hl, ModeNames
    add hl, de
    ld a, [hl+]
    ld h, [hl]
    ld l, a
    call DrawText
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
    ld hl, wTmp32
    call Byte32
    ld hl, wTmp32
    ld de, wTop
    call Add32
    ld hl, wTmp32
    ld de, wTotal
    call Cmp32
    ld a, 100
    ret nc
    ; wAcc = lines × 100, then subtract the total while it fits.
    ld hl, wAcc
    call Zero4
    ld c, 100
.mul:
    push bc
    ld hl, wAcc
    ld de, wTmp32
    call Add32
    pop bc
    dec c
    jr nz, .mul
    ld c, 0
.div:
    push bc
    ld hl, wAcc
    ld de, wTotal
    call Cmp32
    pop bc
    jr c, .done
    push bc
    ld hl, wAcc
    ld de, wTotal
    call Sub32
    pop bc
    inc c
    jr .div
.done:
    ld a, c
    ret

; WriteNumber: a (0-255) at hl as decimal and '%', ended by 0.
WriteNumber:
    ld c, 0                 ; a digit has been written
    ld b, 100
    call .digit
    ld b, 10
    call .digit
    add '0'
    ld [hl+], a
    ld a, '%'
    ld [hl+], a
    xor a
    ld [hl], a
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
    ld hl, wLine
    ld a, [hl+]
    ld b, a
.loop:
    ld a, b
    and a
    ret z
    ld a, [hl+]
    dec b
    cp $01
    jr z, .pen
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

; BufferAddress: hl = the byte of column b at line a. Keeps bc, de.
BufferAddress:
    ld hl, wBuffer
    cp SPLIT_Y
    jr c, .top
    sub SPLIT_Y
    ld hl, wBuffer + HALF
.top:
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
    dw COL * SPLIT_Y
ENDR

; DrawGlyph: glyph de at (wPenX + wPenOffset, wPenY), the glyph bank
; selected; wPenX moves on by its width.
DrawGlyph:
    call GlyphAddress
    ld a, [hl+]
    ld c, a
    and $1F
    bit 7, c
    jr z, .advance
    xor a
.advance:
    ld [wAdvance], a
    ld a, [wPenOffset]
    ld b, a
    ld a, [wPenX]
    add b
    jp c, .done
    cp SCREEN_W
    jp nc, .done
    ld b, a
    and 7
    ld [wShift], a
    ld a, b
    srl a
    srl a
    srl a
    ld b, a                 ; column
    ld a, COLUMNS
    sub b
    cp 3
    jr c, .columns
    ld a, 3
.columns:
    ld [wColumns], a
    ld a, [wPenY]
    cp SCREEN_H
    jp nc, .done
    ld [wRowY], a
    push hl
    call BufferAddress
    ld a, l
    ld [wDest], a
    ld a, h
    ld [wDest + 1], a
    pop hl
    ld a, [wFontHeight]
    and a
    jr z, .done
    ld [wRows], a
.row:
    ld a, [hl+]
    ld b, a
    ld a, [hl+]
    ld c, a
    or b
    jr z, .next
    push hl
    ld e, 0
    ld a, [wShift]
    and a
    jr z, .shifted
    ld d, a
.shift:
    srl b
    rr c
    rr e
    dec d
    jr nz, .shift
.shifted:
    ld a, [wDest]
    ld l, a
    ld a, [wDest + 1]
    ld h, a
    ld a, b
    or [hl]
    ld [hl], a
    ld a, [wColumns]
    dec a
    jr z, .written
    ld d, a
    ld a, l
    add SPLIT_Y
    ld l, a
    jr nc, .second
    inc h
.second:
    ld a, c
    or [hl]
    ld [hl], a
    dec d
    jr z, .written
    ld a, l
    add SPLIT_Y
    ld l, a
    jr nc, .third
    inc h
.third:
    ld a, e
    or [hl]
    ld [hl], a
.written:
    pop hl
.next:
    ; Down a line: the next byte, or the bottom half's first.
    push hl
    ld a, [wDest]
    ld l, a
    ld a, [wDest + 1]
    ld h, a
    ld de, 1
    ld a, [wRowY]
    inc a
    ld [wRowY], a
    cp SPLIT_Y
    jr nz, .down
    ld de, HALF - SPLIT_Y + 1
.down:
    add hl, de
    ld a, l
    ld [wDest], a
    ld a, h
    ld [wDest + 1], a
    pop hl
    ld a, [wRowY]
    cp SCREEN_H
    jr nc, .done
    ld a, [wRows]
    dec a
    ld [wRows], a
    jr nz, .row
.done:
    ld a, [wAdvance]
    ld b, a
    ld a, [wPenX]
    add b
    jr nc, .moved
    ld a, $FF
.moved:
    ld [wPenX], a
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
    ld a, [hl]
    xor d
    ld [hl+], a
    inc c
    ld a, c
    cp SPLIT_Y
    jr nz, .samehalf
    push de
    ld de, HALF - SPLIT_Y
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

; Present: copy wBuffer to VRAM, a byte at a time while the LCD isn't
; reading VRAM (modes 0 and 1); the second bitplane stays 0.
Present:
    ld hl, wBuffer
    ld de, VRAM_TOP
    call .half
    ld hl, wBuffer + HALF
    ld de, VRAM_LOW
.half:
    ld bc, HALF
.loop:
    di
.wait:
    ldh a, [rSTAT]
    and 2
    jr nz, .wait
    ld a, [hl+]
    ld [de], a
    ei
    inc de
    inc de
    dec bc
    ld a, b
    or c
    jr nz, .loop
    ret

; ---- The save

; BuildState: the state to save, in wStateNew: "MBG1", the book (its
; checksum and line count), the top line, scroll setting, scheme, bars.
BuildState:
    ld hl, wStateNew
    ld a, 'M'
    ld [hl+], a
    ld a, 'B'
    ld [hl+], a
    ld a, 'G'
    ld [hl+], a
    ld a, '1'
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
    xor a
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
    ld hl, wStateSaved
    ld de, SAVE_RAM
    ld bc, STATE_LEN
    call Copy
    xor a
    ld [RAM_ENABLE], a
    call BuildState         ; the magic and book id to compare
    ld hl, wStateSaved
    ld de, wStateNew
    ld b, 8
.compare:
    ld a, [de]
    cp [hl]
    ret nz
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
    ret c
    xor a
    ld [wUnsavedFor], a
    ld hl, wStateSaved
    ld de, wStateNew
    ld bc, STATE_LEN
    call Copy
    ld a, $0A
    ld [RAM_ENABLE], a
    xor a
    ld [RAM_BANK], a
    ld hl, SAVE_RAM
    ld de, wStateSaved
    ld bc, STATE_LEN
    call Copy
    xor a
    ld [RAM_ENABLE], a
    ret

; ---- Memory

SECTION "buffer", WRAM0[$C000]
wBuffer: ds 2 * HALF
wLine: ds 256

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
wTmp: ds 2
wFontHeight: ds 1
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
wPressed: ds 1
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
wAdvance: ds 1
wShift: ds 1
wColumns: ds 1
wRows: ds 1
wRowY: ds 1
wDest: ds 2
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
wUnsavedFor: ds 1

SECTION "hram", HRAM
hVBlank: ds 1
hIsCGB: ds 1
