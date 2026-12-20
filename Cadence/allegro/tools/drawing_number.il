; BoomFlow Drawing Number silk tool.
; Reads the active design's drawing number context, places native Allegro
; text on BOARD GEOMETRY/SILKSCREEN_TOP using a chosen Text Block, and undoes
; the latest placement created by this tool.
;
; Pure ASCII only. Entry procedures:
;   boomflow_DrawingNumber_GetCurrent()
;   boomflow_DrawingNumber_Place(text blockId rotation justify mode xMm yMm jobId)
;   boomflow_DrawingNumber_Undo(jobId designName)

; -- JSON helpers -----------------------------------------------------------

procedure( boomflow_dwg_json_escape(str)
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

procedure( boomflow_dwg_json_str(str)
    sprintf(nil "\"%s\"" boomflow_dwg_json_escape(if(stringp(str) then str else "")))
)

procedure( boomflow_dwg_json_num(val)
let((num)
    num = if(numberp(val) then float(val) else 0.0)
    when(num == 0.0
        num = 0.0
    )
    sprintf(nil "%.6f" num)
)
)

procedure( boomflow_dwg_json_bool(val)
    if(val then "true" else "false")
)

procedure( boomflow_dwg_json_err(msg)
    strcat("{\"ok\":false,\"error\":" boomflow_dwg_json_str(msg) "}")
)

; -- Design / unit helpers --------------------------------------------------

procedure( boomflow_dwg_has_design()
let((ret)
    ret = errset(axlDBGetDesign() nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_dwg_current_design_name()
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

procedure( boomflow_dwg_drawing_path()
let((ret path)
    path = ""
    ret = errset(axlGetDrawingName() nil)
    when(ret && stringp(car(ret))
        path = car(ret)
    )
    path
)
)

procedure( boomflow_dwg_design_units_info()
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

procedure( boomflow_dwg_uu_to_mil(uuVal)
let((raw)
    raw = car(errset(axlMKSConvert(float(uuVal) "design" "mils") nil))
    unless(numberp(raw)
        raw = float(uuVal)
    )
    float(raw)
)
)

procedure( boomflow_dwg_uu_to_mm(uuVal)
let((raw)
    raw = car(errset(axlMKSConvert(float(uuVal) "design" "mm") nil))
    unless(numberp(raw)
        raw = boomflow_dwg_uu_to_mil(uuVal) * 25.4 / 1000.0
    )
    float(raw)
)
)

procedure( boomflow_dwg_mm_to_uu(mmVal)
let((raw ret)
    ret = errset(axlMKSConvert(float(mmVal) "mm" "design") nil)
    raw = if(ret then car(ret) else nil)
    unless(numberp(raw)
        ret = errset(axlMKS2UU(sprintf(nil "%.9f mm" float(mmVal))) nil)
        raw = if(ret then car(ret) else nil)
    )
    if(numberp(raw) then float(raw) else nil)
)
)

procedure( boomflow_dwg_num_or(val fallback)
    if(numberp(val) then float(val) else float(fallback))
)

; -- Text Block read --------------------------------------------------------

; Returns (id name width height lineSpace charSpace photoWidth) in mils,
; or nil when the block cannot be read.
procedure( boomflow_dwg_read_block(id)
prog((p name width height lineSpace charSpace photoWidth)
    p = car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(id))) nil))
    unless(p
        return(nil)
    )
    name = car(errset(axlDBTextBlockGetName(fix(id)) nil))
    unless(stringp(name)
        name = ""
    )
    width = boomflow_dwg_num_or(p->width 0.0)
    height = boomflow_dwg_num_or(p->height 0.0)
    lineSpace = boomflow_dwg_num_or(p->lineSpace 0.0)
    charSpace = boomflow_dwg_num_or(p->charSpace 0.0)
    photoWidth = boomflow_dwg_num_or(p->photoWidth 0.0)
    return(list(
        fix(id)
        name
        boomflow_dwg_uu_to_mil(width)
        boomflow_dwg_uu_to_mil(height)
        boomflow_dwg_uu_to_mil(lineSpace)
        boomflow_dwg_uu_to_mil(charSpace)
        boomflow_dwg_uu_to_mil(photoWidth)
    ))
)
)

procedure( boomflow_dwg_read_all_blocks(count)
let((i row rows)
    rows = nil
    i = 1
    while(i <= count
        row = boomflow_dwg_read_block(i)
        when(row
            rows = cons(row rows)
        )
        i = i + 1
    )
    reverse(rows)
)
)

procedure( boomflow_dwg_block_json(row)
    sprintf(nil "{\"id\":%d,\"name\":%s,\"width\":%s,\"height\":%s,\"lineSpace\":%s,\"charSpace\":%s,\"photoWidth\":%s}"
        fix(nth(0 row))
        boomflow_dwg_json_str(nth(1 row))
        boomflow_dwg_json_num(nth(2 row))
        boomflow_dwg_json_num(nth(3 row))
        boomflow_dwg_json_num(nth(4 row))
        boomflow_dwg_json_num(nth(5 row))
        boomflow_dwg_json_num(nth(6 row))
    )
)

procedure( boomflow_dwg_blocks_json(rows)
let((parts)
    parts = nil
    foreach(row rows
        parts = cons(boomflow_dwg_block_json(row) parts)
    )
    strcat("[", buildString(reverse(parts) ","), "]")
)
)

; -- Context ----------------------------------------------------------------

procedure( boomflow_dwg_target_layer_available()
let((ret)
    ret = errset(axlIsLayer("BOARD GEOMETRY/SILKSCREEN_TOP") nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_dwg_layer_available()
let((ret)
    ret = errset(axlLayerGet("BOARD GEOMETRY/SILKSCREEN_TOP") nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_DrawingNumber_GetCurrent()
prog((dsn count unitsInfo blocks blocksJson designName designPath
     readOnly dirtyRes modified layerDbid layerAvailable targetLayer)
    unless(boomflow_dwg_has_design()
        return(boomflow_dwg_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    designName = boomflow_dwg_current_design_name()
    designPath = boomflow_dwg_drawing_path()
    count = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(count) && count >= 0
        count = 0
    )
    unitsInfo = boomflow_dwg_design_units_info()
    blocks = boomflow_dwg_read_all_blocks(count)
    blocksJson = boomflow_dwg_blocks_json(blocks)

    readOnly = nil
    readOnly = errset(axlDBIsReadOnly(dsn) nil)
    readOnly = if(readOnly && car(readOnly) then t else nil)

    modified = nil
    dirtyRes = errset(axlDBIsDesignModified() nil)
    if(dirtyRes then
        modified = if(car(dirtyRes) then t else nil)
    else
        modified = if(car(errset(dsn->modified nil)) then t else nil)
    )

    targetLayer = "BOARD GEOMETRY/SILKSCREEN_TOP"
    layerAvailable = boomflow_dwg_target_layer_available() && boomflow_dwg_layer_available()

    return(sprintf(nil "{\"ok\":true,\"designName\":%s,\"designPath\":%s,\"units\":%s,\"accuracy\":%d,\"readOnly\":%s,\"designModified\":%s,\"targetLayer\":%s,\"targetLayerAvailable\":%s,\"textBlockCount\":%d,\"textBlocks\":%s}"
        boomflow_dwg_json_str(designName)
        boomflow_dwg_json_str(designPath)
        boomflow_dwg_json_str(nth(0 unitsInfo))
        fix(nth(1 unitsInfo))
        boomflow_dwg_json_bool(readOnly)
        boomflow_dwg_json_bool(modified)
        boomflow_dwg_json_str(targetLayer)
        boomflow_dwg_json_bool(layerAvailable)
        fix(count)
        blocksJson
    ))
)
)

; -- Placement --------------------------------------------------------------

procedure( boomflow_dwg_group_name(jobId)
let((clean)
    clean = upperCase(if(stringp(jobId) then jobId else ""))
    sprintf(nil "BFDWG_%s" substring(clean 1 min(16 strlen(clean))))
)
)

procedure( boomflow_dwg_unwrap_dbid(val)
let((cur)
    cur = val
    while(listp(cur) && cur
        cur = car(cur)
    )
    cur
)
)

procedure( boomflow_dwg_get_prop(props targetName)
let((found)
    found = nil
    when(listp(props)
        foreach(pair props
            when(listp(pair) && sprintf(nil "%s" car(pair)) == targetName
                found = cadr(pair)
            )
        )
    )
    found
)
)

procedure( boomflow_dwg_has_line_breaks(str)
let((bad i ch)
    bad = nil
    when(stringp(str)
        for(i 1 strlen(str)
            ch = substring(str i 1)
            when(ch == "\n" || ch == "\r"
                bad = t
            )
        )
    )
    bad
)
)

procedure( boomflow_DrawingNumber_Place(text blockId rotation justify mode xMm yMm jobId)
prog((dsn count unitsInfo designName designPath layerDbid orient pickResult
     xUu yUu xMil yMil xMmOut yMmOut createdRaw txtDb propDict props propVal
     tagged groupName groupDbid rollbackOk photoWidthMil values mark commitRet)
    unless(boomflow_dwg_has_design()
        return(boomflow_dwg_json_err("No design is open."))
    )
    unless(stringp(text) && text != ""
        return(boomflow_dwg_json_err("Drawing number text cannot be empty."))
    )
    when(boomflow_dwg_has_line_breaks(text)
        return(boomflow_dwg_json_err("Drawing number text must be a single line."))
    )
    unless(fixp(blockId) && blockId >= 1
        return(boomflow_dwg_json_err("Text block id must be a positive integer."))
    )
    unless(numberp(rotation)
        return(boomflow_dwg_json_err("Rotation must be a number."))
    )
    unless(stringp(justify) && (justify == "left" || justify == "center" || justify == "right")
        justify = "left"
    )
    unless(stringp(mode) && (mode == "pick" || mode == "xy")
        mode = "pick"
    )
    unless(stringp(jobId) && strlen(jobId) > 0
        return(boomflow_dwg_json_err("Missing placement job id."))
    )

    dsn = axlDBGetDesign()
    designName = boomflow_dwg_current_design_name()
    designPath = boomflow_dwg_drawing_path()
    layerDbid = car(errset(axlLayerGet("BOARD GEOMETRY/SILKSCREEN_TOP") nil))
    unless(layerDbid && boomflow_dwg_target_layer_available() && boomflow_dwg_layer_available()
        return(boomflow_dwg_json_err("Target layer BOARD GEOMETRY/SILKSCREEN_TOP is not available in the current design."))
    )
    when(car(errset(axlDBIsReadOnly(dsn) nil))
        return(boomflow_dwg_json_err("The current design is read-only."))
    )

    count = car(errset(axlDBGetTextBlockCount() nil))
    unless(fixp(count) && count >= 1
        return(boomflow_dwg_json_err("No Text Blocks are defined on the current board. Import a Text Block table first."))
    )
    when(blockId > count
        return(boomflow_dwg_json_err(sprintf(nil "Text block #%d does not exist on the current board." fix(blockId))))
    )
    unless(car(errset(axlGetParam(sprintf(nil "paramTextBlock:%d" fix(blockId))) nil))
        return(boomflow_dwg_json_err(sprintf(nil "Text block #%d is not readable on the current board." fix(blockId))))
    )

    if(mode == "xy" then
        unless(numberp(xMm) && numberp(yMm)
            return(boomflow_dwg_json_err("X and Y positions in mm are required for XY placement."))
        )
        xUu = boomflow_dwg_mm_to_uu(xMm)
        yUu = boomflow_dwg_mm_to_uu(yMm)
        unless(numberp(xUu) && numberp(yUu)
            return(boomflow_dwg_json_err("Unable to convert placement coordinates to design units."))
        )
    else
        axlClearDynamics()
        axlMsgPut("BoomFlow Drawing Number: click a placement point in Allegro (Esc cancels).")
        pickResult = errset(axlEnterPoint() nil)
        pickResult = if(pickResult then car(pickResult) else nil)
        unless(listp(pickResult) && numberp(car(pickResult)) && numberp(cadr(pickResult))
            return(boomflow_dwg_json_err("Placement was cancelled in Allegro."))
        )
        xUu = float(car(pickResult))
        yUu = float(cadr(pickResult))
    )

    orient = make_axlTextOrientation(
        ?textBlock sprintf(nil "%d" fix(blockId))
        ?rotation float(rotation)
        ?mirrored nil
        ?justify justify
    )
    mark = axlDBTransactionStart()
    unless(mark
        return(boomflow_dwg_json_err("Unable to start an Allegro database transaction for the drawing number text."))
    )
    createdRaw = errset(
        axlDBCreateText(text list(float(xUu) float(yUu)) orient "BOARD GEOMETRY/SILKSCREEN_TOP" nil)
        nil
    )
    txtDb = boomflow_dwg_unwrap_dbid(createdRaw)
    unless(txtDb
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Allegro did not create a text object on BOARD GEOMETRY/SILKSCREEN_TOP."))
    )

    propDict = errset(axlDBGetPropDictEntry("BOOMFLOW_DWGNO") nil)
    propDict = if(propDict then car(propDict) else nil)
    unless(propDict
        errset(axlDBCreatePropDictEntry("BOOMFLOW_DWGNO" "string" t) nil)
    )
    tagged = errset(axlDBAddProp(txtDb list("BOOMFLOW_DWGNO" jobId)) nil)
    props = errset(axlDBGetProperties(txtDb) nil)
    props = if(props then car(props) else nil)
    propVal = boomflow_dwg_get_prop(props "BOOMFLOW_DWGNO")
    unless(propVal == jobId
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Created text could not be tagged for ownership; placement was rolled back."))
    )

    groupName = boomflow_dwg_group_name(jobId)
    groupDbid = boomflow_dwg_unwrap_dbid(errset(axlDBCreateGroup(groupName "generic" list(txtDb)) nil))
    unless(groupDbid
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Created text could not be added to a BoomFlow group; placement was rolled back."))
    )
    commitRet = errset(axlDBTransactionCommit(mark) nil)
    unless(commitRet && car(commitRet)
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Could not commit the drawing number placement."))
    )
    mark = nil
    errset(axlVisibleUpdate(t) nil)

    xMil = boomflow_dwg_uu_to_mil(xUu)
    yMil = boomflow_dwg_uu_to_mil(yUu)
    xMmOut = boomflow_dwg_uu_to_mm(xUu)
    yMmOut = boomflow_dwg_uu_to_mm(yUu)
    values = boomflow_dwg_read_block(blockId)
    photoWidthMil = if(values then nth(6 values) else 0.0)

    return(sprintf(nil "{\"ok\":true,\"jobId\":%s,\"designName\":%s,\"designPath\":%s,\"layer\":\"BOARD GEOMETRY/SILKSCREEN_TOP\",\"textBlock\":%d,\"textBlockName\":%s,\"text\":%s,\"rotation\":%s,\"justify\":%s,\"xMil\":%s,\"yMil\":%s,\"xMm\":%s,\"yMm\":%s,\"photoWidthMil\":%s,\"groupName\":%s}"
        boomflow_dwg_json_str(jobId)
        boomflow_dwg_json_str(designName)
        boomflow_dwg_json_str(designPath)
        fix(blockId)
        boomflow_dwg_json_str(if(values then nth(1 values) else ""))
        boomflow_dwg_json_str(text)
        boomflow_dwg_json_num(rotation)
        boomflow_dwg_json_str(justify)
        boomflow_dwg_json_num(xMil)
        boomflow_dwg_json_num(yMil)
        boomflow_dwg_json_num(xMmOut)
        boomflow_dwg_json_num(yMmOut)
        boomflow_dwg_json_num(photoWidthMil)
        boomflow_dwg_json_str(groupName)
    ))
)
)

; -- Undo -------------------------------------------------------------------

procedure( boomflow_DrawingNumber_Undo(jobId designName)
prog((dsn texts textObj props propVal matched deletedCount failedCount
     designNow groupDbid groups groupName mark commitRet)
    unless(boomflow_dwg_has_design()
        return(boomflow_dwg_json_err("No design is open."))
    )
    unless(stringp(jobId) && strlen(jobId) > 0
        return(boomflow_dwg_json_err("Missing placement job id."))
    )
    dsn = axlDBGetDesign()
    designNow = boomflow_dwg_current_design_name()
    when(stringp(designName) && designName != "" && designNow != "" && designName != designNow
        return(boomflow_dwg_json_err("The active design does not match the last placement."))
    )

    texts = errset(dsn->text nil)
    texts = if(texts then car(texts) else nil)
    matched = nil
    foreach(textObj texts
        when(textObj
            props = errset(axlDBGetProperties(textObj) nil)
            props = if(props then car(props) else nil)
            propVal = boomflow_dwg_get_prop(props "BOOMFLOW_DWGNO")
            when(propVal == jobId
                matched = cons(textObj matched)
            )
        )
    )
    unless(matched
        return(boomflow_dwg_json_err("No matching BoomFlow drawing-number text is available to undo."))
    )

    mark = axlDBTransactionStart()
    unless(mark
        return(boomflow_dwg_json_err("Unable to start an Allegro database transaction for undo."))
    )
    deletedCount = 0
    failedCount = 0
    foreach(textObj matched
        if(car(errset(axlDeleteObject(textObj) nil)) then
            deletedCount = deletedCount + 1
        else
            failedCount = failedCount + 1
        )
    )
    when(deletedCount == 0 || failedCount > 0
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Allegro refused to delete the drawing-number text."))
    )

    groupName = boomflow_dwg_group_name(jobId)
    groupDbid = nil
    groups = errset(dsn->groups nil)
    groups = if(groups then car(groups) else nil)
    foreach(g groups
        when(g && g->name == groupName
            groupDbid = g
        )
    )
    when(groupDbid
        errset(axlDBDisbandGroup(groupDbid) nil)
    )
    commitRet = errset(axlDBTransactionCommit(mark) nil)
    unless(commitRet && car(commitRet)
        errset(axlDBTransactionRollback(mark) nil)
        return(boomflow_dwg_json_err("Could not commit the drawing-number undo."))
    )
    mark = nil
    errset(axlVisibleUpdate(t) nil)

    return(sprintf(nil "{\"ok\":true,\"jobId\":%s,\"designName\":%s,\"deletedCount\":%d,\"failedCount\":%d}"
        boomflow_dwg_json_str(jobId)
        boomflow_dwg_json_str(designNow)
        deletedCount
        failedCount
    ))
)
)
