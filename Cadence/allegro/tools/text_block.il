; BoomFlow Text Block table tool.
;
; Reads the active Allegro design's text block table, applies a structural
; table in place (existing blocks updated, missing blocks appended), and
; restores a previous snapshot. All distances cross the bridge in mils;
; conversion to and from the active design units happens here.
;
; This file must stay pure ASCII. Entry procedures:
;   boomflow_TextBlock_GetCurrent()
;   boomflow_TextBlock_Apply(rows)
;   boomflow_TextBlock_Restore(rows expectedDesignName)

; -- JSON helpers -----------------------------------------------------------

procedure( boomflow_tb_json_escape(str)
let((out ch i)
    if(!stringp(str) then
        ""
    else
        out = ""
        for(i 1 strlen(str)
            ch = substring(str i 1)
            cond(
                (ch == "\\" out = strcat(out "\\\\"))
                (ch == "\"" out = strcat(out "\\\""))
                (ch == "\n" out = strcat(out "\\n"))
                (ch == "\r" out = strcat(out "\\r"))
                (ch == "\t" out = strcat(out "\\t"))
                (t out = strcat(out ch))
            )
        )
        out
    )
)
)

procedure( boomflow_tb_json_str(str)
    sprintf(nil "\"%s\"" boomflow_tb_json_escape(if(stringp(str) then str else "")))
)

procedure( boomflow_tb_json_num(val)
let((num)
    num = if(numberp(val) then float(val) else 0.0)
    when(num == 0.0
        num = 0.0
    )
    sprintf(nil "%.6f" num)
)
)

procedure( boomflow_tb_json_err(msg)
    strcat("{\"ok\":false,\"error\":" boomflow_tb_json_str(msg) "}")
)

procedure( boomflow_tb_fail_json(id stage msg)
    sprintf(nil "{\"id\":%d,\"stage\":%s,\"message\":%s}"
        fix(id)
        boomflow_tb_json_str(stage)
        boomflow_tb_json_str(msg)
    )
)

procedure( boomflow_tb_json_array_from_strings(items)
let((out first)
    out = ""
    first = t
    foreach(item items
        unless(first
            out = strcat(out ",")
        )
        first = nil
        out = strcat(out item)
    )
    strcat("[", out, "]")
)
)

procedure( boomflow_tb_id_list_json(ids)
let((out first)
    out = ""
    first = t
    foreach(id ids
        unless(first
            out = strcat(out ",")
        )
        first = nil
        out = strcat(out sprintf(nil "%d" fix(id)))
    )
    strcat("[", out, "]")
)
)

; -- Design / unit helpers --------------------------------------------------

procedure( boomflow_tb_has_design()
let((ret)
    ret = errset(axlDBGetDesign() nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_tb_current_design_name()
let((ret name)
    name = ""
    ret = errset(axlCurrentDesign() nil)
    when(ret && stringp(car(ret))
        name = car(ret)
    )
    when(name == ""
        ret = errset(axlDBGetDesign()->name nil)
        when(ret && stringp(car(ret))
            name = car(ret)
        )
    )
    name
)
)

procedure( boomflow_tb_drawing_path()
let((ret path)
    path = ""
    ret = errset(axlGetDrawingName() nil)
    when(ret && stringp(car(ret))
        path = car(ret)
    )
    path
)
)

procedure( boomflow_tb_design_units_info()
let((info units accuracy dbuperuu)
    units = "mils"
    accuracy = 2
    dbuperuu = 1000
    info = car(errset(axlDBGetDesignUnits() nil))
    when(listp(info)
        when(stringp(nth(0 info))
            units = nth(0 info)
        )
        when(numberp(nth(1 info))
            accuracy = fix(nth(1 info))
        )
        when(numberp(nth(2 info)) && nth(2 info) > 0
            dbuperuu = fix(nth(2 info))
        )
    )
    list(units accuracy dbuperuu)
)
)

; Convert a mil value into the active design unit, rounded to the design
; accuracy grid. Falls back to a simple ratio if the MKS helpers fail.
procedure( boomflow_tb_mil_to_uu(milVal accuracy)
let((raw factor)
    raw = car(errset(axlMKSConvert(float(milVal) "mils") nil))
    unless(numberp(raw)
        raw = car(errset(axlMKS2UU(sprintf(nil "%.9f mils" float(milVal))) nil))
    )
    unless(numberp(raw)
        raw = float(milVal)
    )
    factor = expt(10.0 float(accuracy))
    if(raw >= 0.0 then
        round(raw * factor) / factor
    else
        -round(-raw * factor) / factor
    )
)
)

procedure( boomflow_tb_uu_to_mil(uuVal)
let((raw)
    raw = car(errset(axlMKSConvert(float(uuVal) "design" "mils") nil))
    unless(numberp(raw)
        raw = float(uuVal)
    )
    float(raw)
)
)

procedure( boomflow_tb_num_or(val fallback)
    if(numberp(val) then float(val) else float(fallback))
)

procedure( boomflow_tb_num_equal(a b tolerance)
    abs(float(a) - float(b)) <= float(tolerance)
)

; -- Block read helpers -----------------------------------------------------

; Returns (id name width height lineSpace charSpace photoWidth) in mils,
; or nil when the block cannot be read.
procedure( boomflow_tb_read_block(id)
prog((p name width height lineSpace charSpace photoWidth)
    p = car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(id))) nil))
    unless(p
        return(nil)
    )
    name = car(errset(axlDBTextBlockGetName(fix(id)) nil))
    unless(stringp(name)
        name = ""
    )
    width = boomflow_tb_num_or(p->width 0.0)
    height = boomflow_tb_num_or(p->height 0.0)
    lineSpace = boomflow_tb_num_or(p->lineSpace 0.0)
    charSpace = boomflow_tb_num_or(p->charSpace 0.0)
    photoWidth = boomflow_tb_num_or(p->photoWidth 0.0)
    return(list(
        fix(id)
        name
        boomflow_tb_uu_to_mil(width)
        boomflow_tb_uu_to_mil(height)
        boomflow_tb_uu_to_mil(lineSpace)
        boomflow_tb_uu_to_mil(charSpace)
        boomflow_tb_uu_to_mil(photoWidth)
    ))
)
)

procedure( boomflow_tb_read_all_blocks(count)
let((i row rows)
    rows = nil
    i = 1
    while(i <= count
        row = boomflow_tb_read_block(i)
        when(row
            rows = cons(row rows)
        )
        i = i + 1
    )
    reverse(rows)
)
)

procedure( boomflow_tb_block_json(row)
    sprintf(nil "{\"id\":%d,\"name\":%s,\"width\":%s,\"height\":%s,\"lineSpace\":%s,\"charSpace\":%s,\"photoWidth\":%s}"
        fix(nth(0 row))
        boomflow_tb_json_str(nth(1 row))
        boomflow_tb_json_num(nth(2 row))
        boomflow_tb_json_num(nth(3 row))
        boomflow_tb_json_num(nth(4 row))
        boomflow_tb_json_num(nth(5 row))
        boomflow_tb_json_num(nth(6 row))
    )
)

procedure( boomflow_tb_blocks_json(rows)
let((out first)
    out = ""
    first = t
    foreach(row rows
        unless(first
            out = strcat(out ",")
        )
        first = nil
        out = strcat(out boomflow_tb_block_json(row))
    )
    strcat("[", out, "]")
)
)

; -- Row validation ---------------------------------------------------------

; Input rows: (id name width height lineSpace charSpace photoWidth) with
; widths and heights in mils. Returns (ok errors rowTable).
procedure( boomflow_tb_prepare_rows(rows)
let((tbl errors row id name width height lineSpace charSpace photoWidth
     idx key)
    tbl = makeTable("boomflow_tb_row_map" nil)
    errors = nil
    when(!listp(rows)
        rows = list()
    )
    idx = 0
    foreach(row rows
        idx = idx + 1
        cond(
            (!listp(row) || length(row) < 7
                errors = cons(sprintf(nil "Row %d is malformed." idx) errors)
            )
            (t
                id = nth(0 row)
                name = if(stringp(nth(1 row)) then nth(1 row) else "")
                width = nth(2 row)
                height = nth(3 row)
                lineSpace = nth(4 row)
                charSpace = nth(5 row)
                photoWidth = nth(6 row)
                cond(
                    (!fixp(id) || id < 1 || id > 64
                        errors = cons(sprintf(nil "Block id must be an integer from 1 to 64 (row %d)." idx) errors)
                    )
                    (!numberp(width) || width <= 0.0
                        errors = cons(sprintf(nil "Block #%L width must be greater than 0." id) errors)
                    )
                    (!numberp(height) || height <= 0.0
                        errors = cons(sprintf(nil "Block #%L height must be greater than 0." id) errors)
                    )
                    (!numberp(lineSpace) || lineSpace < 0.0
                        errors = cons(sprintf(nil "Block #%L lineSpace must be non-negative." id) errors)
                    )
                    (!numberp(charSpace) || charSpace < 0.0
                        errors = cons(sprintf(nil "Block #%L charSpace must be non-negative." id) errors)
                    )
                    (!numberp(photoWidth) || photoWidth < 0.0
                        errors = cons(sprintf(nil "Block #%L photoWidth must be non-negative." id) errors)
                    )
                    (t
                        key = sprintf(nil "%d" id)
                        when(tbl[key]
                            errors = cons(sprintf(nil "Duplicate block id %d." id) errors)
                        )
                        unless(tbl[key]
                            tbl[key] = list(
                                id
                                name
                                float(width)
                                float(height)
                                float(lineSpace)
                                float(charSpace)
                                float(photoWidth)
                            )
                        )
                    )
                )
            )
        )
    )
    list(if(errors then nil else t) reverse(errors) tbl)
)
)

; -- Block update / create helpers -----------------------------------------

; Update one existing block. Returns (status failureJsonOrNil), where status
; is "updated", "unchanged", or "failed".
procedure( boomflow_tb_update_block(id row accuracy)
prog((name width height lineSpace charSpace photoWidth p curName
      wUu hUu lsUu csUu pwUu tolerance changedNumeric changedName
      writeErr anyApplied setRet p2 curName2)
    name = nth(1 row)
    width = nth(2 row)
    height = nth(3 row)
    lineSpace = nth(4 row)
    charSpace = nth(5 row)
    photoWidth = nth(6 row)

    tolerance = expt(10.0 -float(accuracy)) * 0.25
    when(tolerance < 0.000000001
        tolerance = 0.000000001
    )

    wUu = boomflow_tb_mil_to_uu(width accuracy)
    hUu = boomflow_tb_mil_to_uu(height accuracy)
    lsUu = boomflow_tb_mil_to_uu(lineSpace accuracy)
    csUu = boomflow_tb_mil_to_uu(charSpace accuracy)
    pwUu = boomflow_tb_mil_to_uu(photoWidth accuracy)

    p = car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(id))) nil))
    unless(p
        return(list("failed" boomflow_tb_fail_json(id "read" "Unable to read text block.")))
    )

    curName = car(errset(axlDBTextBlockGetName(fix(id)) nil))
    unless(stringp(curName)
        curName = ""
    )

    changedNumeric = or(
        !boomflow_tb_num_equal(boomflow_tb_num_or(p->width 0.0) wUu tolerance)
        !boomflow_tb_num_equal(boomflow_tb_num_or(p->height 0.0) hUu tolerance)
        !boomflow_tb_num_equal(boomflow_tb_num_or(p->lineSpace 0.0) lsUu tolerance)
        !boomflow_tb_num_equal(boomflow_tb_num_or(p->charSpace 0.0) csUu tolerance)
        !boomflow_tb_num_equal(boomflow_tb_num_or(p->photoWidth 0.0) pwUu tolerance)
    )
    changedName = curName != name

    when(!changedNumeric && !changedName
        return(list("unchanged" nil))
    )

    writeErr = ""
    anyApplied = nil

    when(changedNumeric
        p->width = wUu
        p->height = hUu
        p->lineSpace = lsUu
        p->charSpace = csUu
        p->photoWidth = pwUu
        setRet = errset(axlSetParam(p) nil)
        if(setRet && car(setRet) then
            anyApplied = t
        else
            writeErr = "axlSetParam failed."
        )
    )

    when(writeErr == "" && changedName
        setNameRet = errset(
            axlDBTextBlockSetName(fix(id) if(name == "" then nil else name))
            nil
        )
        if(setNameRet && car(setNameRet) then
            anyApplied = t
        else
            writeErr = "axlDBTextBlockSetName failed."
        )
    )

    when(writeErr == ""
        p2 = car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(id))) nil))
        curName2 = car(errset(axlDBTextBlockGetName(fix(id)) nil))
        unless(stringp(curName2)
            curName2 = ""
        )
        cond(
            (!p2
                writeErr = "Readback of text block failed."
            )
            (or(
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->width 0.0) wUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->height 0.0) hUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->lineSpace 0.0) lsUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->charSpace 0.0) csUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->photoWidth 0.0) pwUu tolerance)
                curName2 != name
            )
                writeErr = "Readback mismatch after updating text block."
            )
        )
    )

    if(writeErr != "" then
        if(anyApplied then
            return(list("updated" boomflow_tb_fail_json(id "verify" writeErr)))
        else
            return(list("failed" boomflow_tb_fail_json(id "update" writeErr)))
        )
    else
        return(list("updated" nil))
    )
)
)

procedure( boomflow_tb_create_block(id row accuracy)
prog((name width height lineSpace charSpace photoWidth wUu hUu lsUu csUu
      pwUu ret newBlock nameErr setRet p2 curName2 tolerance verifyErr)
    name = nth(1 row)
    width = nth(2 row)
    height = nth(3 row)
    lineSpace = nth(4 row)
    charSpace = nth(5 row)
    photoWidth = nth(6 row)

    wUu = boomflow_tb_mil_to_uu(width accuracy)
    hUu = boomflow_tb_mil_to_uu(height accuracy)
    lsUu = boomflow_tb_mil_to_uu(lineSpace accuracy)
    csUu = boomflow_tb_mil_to_uu(charSpace accuracy)
    pwUu = boomflow_tb_mil_to_uu(photoWidth accuracy)

    ret = errset(
        axlDBTextBlockCreate(
            0
            ?width wUu
            ?height hUu
            ?lineSpace lsUu
            ?charSpace csUu
            ?photoWidth pwUu
        )
        nil
    )
    newBlock = if(ret then car(ret) else nil)
    unless(fixp(newBlock)
        return(list("failed" nil nil
            boomflow_tb_fail_json(id "create" "axlDBTextBlockCreate returned nil.")
        ))
    )
    when(newBlock != id
        return(list("created" newBlock t
            boomflow_tb_fail_json(id "create"
                sprintf(nil "Created block number mismatch (got #%d)." newBlock))
        ))
    )

    nameErr = ""
    when(name != ""
        setRet = errset(axlDBTextBlockSetName(id name) nil)
        unless(setRet && car(setRet)
            nameErr = "axlDBTextBlockSetName failed."
        )
    )

    tolerance = expt(10.0 -float(accuracy)) * 0.25
    when(tolerance < 0.000000001
        tolerance = 0.000000001
    )
    p2 = car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(id))) nil))
    curName2 = car(errset(axlDBTextBlockGetName(fix(id)) nil))
    unless(stringp(curName2)
        curName2 = ""
    )
    verifyErr = ""
    when(nameErr == ""
        unless(p2
            verifyErr = "Readback of created text block failed."
        )
        when(verifyErr == ""
            when(or(
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->width 0.0) wUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->height 0.0) hUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->lineSpace 0.0) lsUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->charSpace 0.0) csUu tolerance)
                !boomflow_tb_num_equal(boomflow_tb_num_or(p2->photoWidth 0.0) pwUu tolerance)
                curName2 != name
            )
                verifyErr = "Readback mismatch after creating text block."
            )
        )
    )
    when(nameErr == "" && verifyErr != ""
        nameErr = verifyErr
    )
    if(nameErr != "" then
        return(list("created" id t boomflow_tb_fail_json(id "verify" nameErr)))
    else
        return(list("created" id nil nil))
    )
)
)

; -- Entry points -----------------------------------------------------------

procedure( boomflow_TextBlock_GetCurrent()
prog((count unitsInfo accuracy units activeBlock maxBlock i row rows
     blocksJson designName designPath)
    unless(boomflow_tb_has_design()
        return(boomflow_tb_json_err("No design is open."))
    )
    count = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(count) && count >= 0
        count = 0
    )
    unitsInfo = boomflow_tb_design_units_info()
    units = nth(0 unitsInfo)
    accuracy = nth(1 unitsInfo)
    activeBlock = car(errset(axlDBControl('activeTextBlock) nil))
    unless(fixp(activeBlock) activeBlock = 1)
    maxBlock = car(errset(axlDBControl('maxTextBlock) nil))
    unless(fixp(maxBlock) maxBlock = count)
    designName = boomflow_tb_current_design_name()
    designPath = boomflow_tb_drawing_path()
    rows = boomflow_tb_read_all_blocks(count)
    blocksJson = boomflow_tb_blocks_json(rows)
    return(sprintf(nil "{\"ok\":true,\"designName\":%s,\"designPath\":%s,\"units\":%s,\"accuracy\":%d,\"count\":%d,\"maxBlock\":%d,\"activeBlock\":%d,\"blocks\":%s}"
        boomflow_tb_json_str(designName)
        if(designPath == "" then "null" else boomflow_tb_json_str(designPath))
        boomflow_tb_json_str(units)
        accuracy
        count
        maxBlock
        activeBlock
        blocksJson
    ))
)
)

procedure( boomflow_TextBlock_Apply(rows)
prog((prepared ok errors rowTbl currentCount maxId i row result status failJson
      updated unchanged created failed currentUnits accuracy currentName
      currentPath beforeRows afterRows beforeCount afterCount createFailed
      createdId mismatch designNameJson designPathJson)
    unless(boomflow_tb_has_design()
        return(boomflow_tb_json_err("No design is open."))
    )
    prepared = boomflow_tb_prepare_rows(rows)
    ok = car(prepared)
    errors = cadr(prepared)
    rowTbl = caddr(prepared)
    unless(ok
        return(boomflow_tb_json_err(if(car(errors) then car(errors) else "Invalid text block rows.")))
    )

    currentCount = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(currentCount) && currentCount >= 0
        currentCount = 0
    )

    maxId = 0
    for(i 1 64
        when(rowTbl[sprintf(nil "%d" i)] && i > maxId
            maxId = i
        )
    )
    when(maxId == 0
        return(boomflow_tb_json_err("No text blocks to apply."))
    )

    ; New blocks must form a complete sequence above the current block count.
    when(maxId > currentCount
        for(i currentCount + 1 maxId
            unless(rowTbl[sprintf(nil "%d" i)]
                return(boomflow_tb_json_err(sprintf(nil "Missing block #%d: new blocks #%d through #%d must all be present." i currentCount + 1 maxId)))
            )
        )
    )

    currentUnits = boomflow_tb_design_units_info()
    accuracy = nth(1 currentUnits)
    currentName = boomflow_tb_current_design_name()
    currentPath = boomflow_tb_drawing_path()
    beforeRows = boomflow_tb_read_all_blocks(currentCount)
    beforeCount = currentCount

    updated = nil
    unchanged = nil
    created = nil
    failed = nil

    for(i 1 currentCount
        row = rowTbl[sprintf(nil "%d" i)]
        when(row
            result = boomflow_tb_update_block(i row accuracy)
            status = car(result)
            failJson = cadr(result)
            cond(
                (status == "updated"
                    updated = cons(i updated)
                    when(failJson failed = cons(failJson failed))
                )
                (status == "unchanged"
                    unchanged = cons(i unchanged)
                )
                (t
                    when(failJson failed = cons(failJson failed))
                )
            )
        )
    )

    createFailed = nil
    when(maxId > currentCount
        for(i currentCount + 1 maxId
            row = rowTbl[sprintf(nil "%d" i)]
            if(createFailed then
                failed = cons(
                    boomflow_tb_fail_json(i "create" "Skipped after an earlier create failure.")
                    failed
                )
            else
                result = boomflow_tb_create_block(i row accuracy)
                status = car(result)
                createdId = nth(1 result)
                mismatch = nth(2 result)
                failJson = nth(3 result)
                when(status == "created" && createdId
                    created = cons(createdId created)
                )
                when(failJson
                    failed = cons(failJson failed)
                )
                when(or(status != "created" mismatch)
                    createFailed = t
                )
            )
        )
    )

    afterCount = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(afterCount) && afterCount >= 0
        afterCount = currentCount
    )
    afterRows = boomflow_tb_read_all_blocks(afterCount)

    designNameJson = boomflow_tb_json_str(currentName)
    designPathJson = if(currentPath == "" then "null" else boomflow_tb_json_str(currentPath))
    updated = reverse(updated)
    unchanged = reverse(unchanged)
    created = reverse(created)
    failed = reverse(failed)

    return(sprintf(nil "{\"ok\":true,\"designName\":%s,\"designPath\":%s,\"units\":%s,\"accuracy\":%d,\"beforeCount\":%d,\"afterCount\":%d,\"beforeBlocks\":%s,\"afterBlocks\":%s,\"updated\":%s,\"created\":%s,\"unchanged\":%s,\"failed\":%s}"
        designNameJson
        designPathJson
        boomflow_tb_json_str(nth(0 currentUnits))
        accuracy
        beforeCount
        afterCount
        boomflow_tb_blocks_json(beforeRows)
        boomflow_tb_blocks_json(afterRows)
        boomflow_tb_id_list_json(updated)
        boomflow_tb_id_list_json(created)
        boomflow_tb_id_list_json(unchanged)
        boomflow_tb_json_array_from_strings(failed)
    ))
)
)

procedure( boomflow_TextBlock_Restore(rows expectedDesignName)
prog((prepared ok errors rowTbl currentCount currentUnits accuracy
      currentName currentPath beforeRows afterRows updated unchanged failed
      i row result status failJson)
    unless(boomflow_tb_has_design()
        return(boomflow_tb_json_err("No design is open."))
    )
    currentName = boomflow_tb_current_design_name()
    when(
        stringp(expectedDesignName)
        && expectedDesignName != ""
        && currentName != expectedDesignName
        return(boomflow_tb_json_err(sprintf(nil "Design mismatch: expected %s but current design is %s." expectedDesignName currentName)))
    )

    prepared = boomflow_tb_prepare_rows(rows)
    ok = car(prepared)
    errors = cadr(prepared)
    rowTbl = caddr(prepared)
    unless(ok
        return(boomflow_tb_json_err(if(car(errors) then car(errors) else "Invalid snapshot rows.")))
    )

    currentCount = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(currentCount) && currentCount >= 0
        currentCount = 0
    )
    for(i 1 64
        when(rowTbl[sprintf(nil "%d" i)] && i > currentCount
            return(boomflow_tb_json_err(sprintf(nil "Snapshot references missing block #%d; current design has only %d blocks." i currentCount)))
        )
    )

    currentUnits = boomflow_tb_design_units_info()
    accuracy = nth(1 currentUnits)
    currentPath = boomflow_tb_drawing_path()
    beforeRows = boomflow_tb_read_all_blocks(currentCount)

    updated = nil
    unchanged = nil
    failed = nil

    for(i 1 currentCount
        row = rowTbl[sprintf(nil "%d" i)]
        when(row
            result = boomflow_tb_update_block(i row accuracy)
            status = car(result)
            failJson = cadr(result)
            cond(
                (status == "updated"
                    updated = cons(i updated)
                    when(failJson failed = cons(failJson failed))
                )
                (status == "unchanged"
                    unchanged = cons(i unchanged)
                )
                (t
                    when(failJson failed = cons(failJson failed))
                )
            )
        )
    )

    afterRows = boomflow_tb_read_all_blocks(currentCount)
    updated = reverse(updated)
    unchanged = reverse(unchanged)
    failed = reverse(failed)
    return(sprintf(nil "{\"ok\":true,\"designName\":%s,\"designPath\":%s,\"units\":%s,\"accuracy\":%d,\"count\":%d,\"beforeBlocks\":%s,\"afterBlocks\":%s,\"updated\":%s,\"unchanged\":%s,\"failed\":%s}"
        boomflow_tb_json_str(currentName)
        if(currentPath == "" then "null" else boomflow_tb_json_str(currentPath))
        boomflow_tb_json_str(nth(0 currentUnits))
        accuracy
        currentCount
        boomflow_tb_blocks_json(beforeRows)
        boomflow_tb_blocks_json(afterRows)
        boomflow_tb_id_list_json(updated)
        boomflow_tb_id_list_json(unchanged)
        boomflow_tb_json_array_from_strings(failed)
    ))
)
)
