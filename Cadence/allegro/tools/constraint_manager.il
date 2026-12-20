; BoomFlow Constraint Manager template tool (Allegro 17.4 + High Speed).
; Reads the active design's managed constraint objects, matches wildcard
; NetClass network rules, applies structured templates (Physical/Spacing/
; Electrical CSets, NetClass membership, Class-Class spacing, differential
; pairs) in place, and captures/restores a managed-subset snapshot.
;
; Pure ASCII only. Entry procedures:
;   boomflow_CM_GetCurrent()
;   boomflow_CM_MatchPatterns(patternsList)
;   boomflow_CM_Apply(physList spacingList elecList ncList ccList autoList explicitList refreshDrc)
;   boomflow_CM_CaptureSnapshot()
;   boomflow_CM_Rollback(physSnap spacingSnap elecSnap ncSnap ccSnap dpNames netSnap createdPhys createdSpace createdElec createdNc createdCc createdDp refreshDrc)

; -- JSON helpers -----------------------------------------------------------

procedure( boomflow_cm_json_escape(str)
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

procedure( boomflow_cm_json_str_raw(str)
    sprintf(nil "\"%s\"" boomflow_cm_json_escape(if(stringp(str) then str else "")))
)

procedure( boomflow_cm_num_str(val)
let((num txt)
    num = if(numberp(val) then float(val) else 0.0)
    when(num == 0.0 num = 0.0)
    txt = sprintf(nil "%.6f" num)
    ; trim trailing zeros and dot
    let((endPos done ch)
        endPos = strlen(txt)
        done = nil
        while(!done && endPos > 1
            ch = substring(txt endPos 1)
            if(ch == "0" then
                endPos = endPos - 1
            else if(ch == "." then
                endPos = endPos - 1
                done = t
            else
                done = t
            )
        )
        )
        txt = substring(txt 1 endPos)
    )
    if(txt == "-0" then "0" else if(txt == "" then "0" else txt))
)
)

procedure( boomflow_cm_json_num_raw(val)
let((num)
    num = if(numberp(val) then float(val) else 0.0)
    when(num == 0.0 num = 0.0)
    sprintf(nil "%.6f" num)
)
)

procedure( boomflow_cm_json_bool_raw(val)
    if(val then "true" else "false")
)

procedure( boomflow_cm_json_err(msg)
    strcat("{\"ok\":false,\"error\":" boomflow_cm_json_str_raw(msg) "}")
)

procedure( boomflow_cm_kv_str(key val)
    strcat(boomflow_cm_json_str_raw(key) ":" boomflow_cm_json_str_raw(if(stringp(val) then val else "")))
)

procedure( boomflow_cm_kv_num(key val)
    strcat(boomflow_cm_json_str_raw(key) ":" boomflow_cm_json_num_raw(val))
)

procedure( boomflow_cm_kv_bool(key val)
    strcat(boomflow_cm_json_str_raw(key) ":" boomflow_cm_json_bool_raw(val))
)

procedure( boomflow_cm_kv_raw(key raw)
    strcat(boomflow_cm_json_str_raw(key) ":" raw)
)

procedure( boomflow_cm_obj(parts)
    strcat("{" buildString(reverse(parts) ",") "}")
)

procedure( boomflow_cm_arr(parts)
    strcat("[" buildString(reverse(parts) ",") "]")
)

procedure( boomflow_cm_str_arr(vals)
let((parts)
    parts = nil
    when(listp(vals)
        foreach(val vals
            parts = cons(boomflow_cm_json_str_raw(if(stringp(val) then val else "")) parts)
        )
    )
    boomflow_cm_arr(parts)
)
)

procedure( boomflow_cm_change_obj(field before afterVal)
    boomflow_cm_obj(list(
        boomflow_cm_kv_str("field" field)
        boomflow_cm_kv_str("before" before)
        boomflow_cm_kv_str("after" afterVal)
    ))
)

procedure( boomflow_cm_mismatch_obj(field expected actual)
    boomflow_cm_obj(list(
        boomflow_cm_kv_str("field" field)
        boomflow_cm_kv_str("expected" expected)
        boomflow_cm_kv_str("actual" actual)
    ))
)

procedure( boomflow_cm_result_json(category name status action created errorMsg warnings notes fields mismatches cleared addedNets movedNets removedNets matchedCount count)
    boomflow_cm_obj(list(
        boomflow_cm_kv_str("category" category)
        boomflow_cm_kv_str("name" name)
        boomflow_cm_kv_str("status" status)
        boomflow_cm_kv_str("action" action)
        boomflow_cm_kv_bool("created" created)
        boomflow_cm_kv_str("error" if(stringp(errorMsg) then errorMsg else ""))
        boomflow_cm_kv_raw("warnings" boomflow_cm_str_arr(warnings))
        boomflow_cm_kv_raw("notes" boomflow_cm_str_arr(notes))
        boomflow_cm_kv_raw("fields" boomflow_cm_arr(fields))
        boomflow_cm_kv_raw("mismatches" boomflow_cm_arr(mismatches))
        boomflow_cm_kv_raw("cleared" boomflow_cm_str_arr(cleared))
        boomflow_cm_kv_raw("addedNets" boomflow_cm_str_arr(addedNets))
        boomflow_cm_kv_raw("movedNets" boomflow_cm_str_arr(movedNets))
        boomflow_cm_kv_raw("removedNets" boomflow_cm_str_arr(removedNets))
        boomflow_cm_kv_num("matchedCount" if(numberp(matchedCount) then matchedCount else 0))
        boomflow_cm_kv_num("count" if(numberp(count) then count else 0))
    ))
)

; -- Basic helpers ----------------------------------------------------------

procedure( boomflow_cm_as_str(val)
    cond(
        (stringp(val) val)
        (symbolp(val) sprintf(nil "%s" val))
        (numberp(val) boomflow_cm_num_str(val))
        (t "")
    )
)

procedure( boomflow_cm_trim(val)
let((str i j len ch)
    str = if(stringp(val) then val else "")
    len = strlen(str)
    i = 1
    while(i <= len && member(substring(str i 1) list(" " "\t" "\n" "\r")) i = i + 1)
    j = len
    while(j >= i && member(substring(str j 1) list(" " "\t" "\n" "\r")) j = j - 1)
    if(j < i then "" else substring(str i j - i + 1))
)
)

procedure( boomflow_cm_upper_trim(val)
    upperCase(boomflow_cm_trim(val))
)

procedure( boomflow_cm_compact(val)
let((str out i ch)
    str = upperCase(if(stringp(val) then val else ""))
    out = ""
    for(i 1 strlen(str)
        ch = substring(str i 1)
        unless(ch == " " || ch == "\t" || ch == "\n" || ch == "\r"
            out = strcat(out ch)
        )
    )
    out
)
)

procedure( boomflow_cm_is_number_str(str)
prog((s n i ch hasInt hasDot fracDigits inExp expDigits expSignUsed digits)
    digits = list("0" "1" "2" "3" "4" "5" "6" "7" "8" "9")
    s = boomflow_cm_trim(str)
    n = strlen(s)
    when(n == 0 return(nil))
    i = 1
    ch = substring(s i 1)
    when(ch == "+" || ch == "-" i = i + 1)
    hasInt = nil
    hasDot = nil
    fracDigits = nil
    inExp = nil
    expDigits = nil
    expSignUsed = nil
    while(i <= n
        ch = substring(s i 1)
        cond(
            (member(ch digits)
                if(inExp then expDigits = t
                    else if(hasDot then fracDigits = t else hasInt = t))
            )
            (ch == "." && !hasDot && !inExp && hasInt
                hasDot = t
            )
            ((ch == "e" || ch == "E") && !inExp && hasInt && (!hasDot || fracDigits)
                inExp = t
            )
            ((ch == "+" || ch == "-") && inExp && !expDigits && !expSignUsed
                expSignUsed = t
            )
            (t return(nil))
        )
        i = i + 1
    )
    return(if(hasInt && (!hasDot || fracDigits) && (!inExp || expDigits) then t else nil))
)
)

procedure( boomflow_cm_normalize_unit_value(val)
let((s i pos head tail)
    s = boomflow_cm_trim(val)
    when(stringp(s) && s != ""
        pos = 0
        for(i 1 strlen(s)
            when(substring(s i 1) == " " pos = i)
        )
        when(pos > 1
            head = boomflow_cm_trim(substring(s 1 pos - 1))
            tail = upperCase(boomflow_cm_trim(substring(s pos + 1 strlen(s) - pos)))
            when(boomflow_cm_is_number_str(head) && member(tail list("MIL" "MM" "MICRON" "UM" "INCH" "CM"))
                s = head
            )
        )
    )
    s
)
)

procedure( boomflow_cm_val_to_str(val)
    cond(
        ((val == t) "true")
        ((val == nil) "false")
        ((stringp val)
            let((u)
                u = upperCase(boomflow_cm_trim(val))
                if(u == "T" then "true"
                    else if(u == "NIL" then "false"
                        else val))
            )
        )
        ((symbolp val)
            let((s u)
                s = sprintf(nil "%s" val)
                u = upperCase(s)
                if(u == "T" then "true"
                    else if(u == "NIL" then "false" else s))
            )
        )
        ((numberp val) boomflow_cm_num_str(val))
        (t "")
    )
)

procedure( boomflow_cm_parse_value(str)
let((s ls)
    s = boomflow_cm_trim(str)
    ls = lowerCase(s)
    cond(
        ((ls == "true" || ls == "t") "true")
        ((ls == "false" || ls == "nil") "false")
        (boomflow_cm_is_number_str(s) atof(s))
        ((ls == "") "")
        (t s)
    )
)
)

procedure( boomflow_cm_errset_value_ok(res)
    if(listp(res) && res && car(res) then t else nil)
)

procedure( boomflow_cm_bool_canonical(str)
let((s u)
    s = if(stringp(str) then boomflow_cm_trim(str) else "")
    u = upperCase(s)
    cond(
        ((u == "T" || u == "TRUE") "true")
        ((u == "NIL" || u == "FALSE") "false")
        (t s)
    )
)
)

procedure( boomflow_cm_boolean_conflict(a b)
let((sa sb)
    sa = lowerCase(boomflow_cm_bool_canonical(if(stringp(a) then a else "")))
    sb = lowerCase(boomflow_cm_bool_canonical(if(stringp(b) then b else "")))
    if(member(sa list("true" "false")) && member(sb list("true" "false")) && sa != sb then t else nil)
)
)

procedure( boomflow_cm_unit_key(unit)
let((u)
    u = upperCase(boomflow_cm_trim(unit))
    cond(
        ((u == "MILS") "MIL")
        ((u == "INCHES") "INCH")
        ((u == "MICRONS") "MICRON")
        ((u == "OHMS") "OHM")
        ((u == "METERS") "METER")
        (t u)
    )
)
)

procedure( boomflow_cm_length_factor(unit)
let((u)
    u = boomflow_cm_unit_key(unit)
    cond(
        ((u == "MIL") 0.0000254)
        ((u == "MM") 0.001)
        ((u == "MICRON" || u == "UM") 0.000001)
        ((u == "INCH") 0.0254)
        ((u == "CM") 0.01)
        ((u == "METER" || u == "M") 1.0)
        (t nil)
    )
)
)

procedure( boomflow_cm_split_scalar_qty(str)
prog((s n i ch digits hasInt hasFrac savePos expStart result)
    s = boomflow_cm_trim(str)
    n = strlen(s)
    when(n == 0 return(nil))
    digits = list("0" "1" "2" "3" "4" "5" "6" "7" "8" "9")
    i = 1
    ch = substring(s i 1)
    when(ch == "+" || ch == "-" i = i + 1)
    hasInt = nil
    while(i <= n && member(substring(s i 1) digits)
        hasInt = t
        i = i + 1
    )
    hasFrac = nil
    if(i <= n && substring(s i 1) == "." then
        let((dotPos fracStart)
            dotPos = i
            i = i + 1
            fracStart = i
            while(i <= n && member(substring(s i 1) digits)
                hasFrac = t
                i = i + 1
            )
            when(!hasFrac i = dotPos)
        )
    )
    when(!hasInt && !hasFrac return(nil))
    if(i <= n && (substring(s i 1) == "e" || substring(s i 1) == "E") then
        savePos = i
        i = i + 1
        when(i <= n && (substring(s i 1) == "+" || substring(s i 1) == "-") i = i + 1)
        expStart = i
        while(i <= n && member(substring(s i 1) digits) i = i + 1)
        when(i == expStart i = savePos)
    )
    let((numText numRes suffix)
        numText = substring(s 1 i - 1)
        numRes = errset(atof(numText) nil)
        unless(numRes && numberp(car(numRes)) return(nil))
        suffix = if(i > n then "" else boomflow_cm_trim(substring(s i n - i + 1)))
        result = list(car(numRes) suffix)
    )
    return(result)
)
)

procedure( boomflow_cm_scalar_equal(a b)
let((sa sb ba bb qa qb na nb ua ub fa fb ca cb scale)
    sa = if(stringp(a) then boomflow_cm_trim(a) else "")
    sb = if(stringp(b) then boomflow_cm_trim(b) else "")
    if(upperCase(sa) == upperCase(sb) then
        t
    else
        ba = lowerCase(boomflow_cm_bool_canonical(sa))
        bb = lowerCase(boomflow_cm_bool_canonical(sb))
        if(member(ba list("true" "false")) && member(bb list("true" "false")) && ba == bb then
            t
        else
            qa = boomflow_cm_split_scalar_qty(sa)
            qb = boomflow_cm_split_scalar_qty(sb)
            if(qa && qb then
                na = car(qa)
                nb = car(qb)
                ua = boomflow_cm_unit_key(nth(1 qa))
                ub = boomflow_cm_unit_key(nth(1 qb))
                if(ua == ub then
                    abs(na - nb) < 0.0001000001
                else
                    fa = boomflow_cm_length_factor(ua)
                    fb = boomflow_cm_length_factor(ub)
                    if(fa != nil && fb != nil then
                        ca = na * fa
                        cb = nb * fb
                        scale = max(max(abs(ca) abs(cb)) 0.000000000001)
                        abs(ca - cb) <= 0.0001 * scale
                    else
                        nil
                    )
                )
            else
                nil
            )
        )
    )
)
)

procedure( boomflow_cm_split_colon(str)
let((out startPos i n)
    out = nil
    startPos = 1
    n = strlen(str)
    for(i 1 n
        when(substring(str i 1) == ":"
            out = cons(boomflow_cm_trim(substring(str startPos i - startPos)) out)
            startPos = i + 1
        )
    )
    if(startPos <= n then
        out = cons(boomflow_cm_trim(substring(str startPos n - startPos + 1)) out)
    else
        out = cons("" out)
    )
    reverse(out)
)
)

procedure( boomflow_cm_values_equal_depth(a b depth)
let((sa sb)
    sa = if(stringp(a) then boomflow_cm_trim(a) else if(numberp(a) then boomflow_cm_num_str(a) else ""))
    sb = if(stringp(b) then boomflow_cm_trim(b) else if(numberp(b) then boomflow_cm_num_str(b) else ""))
    cond(
        ((upperCase(sa) == upperCase(sb)) t)
        (boomflow_cm_scalar_equal(sa sb) t)
        ((depth < 3 && boomflow_cm_contains_char(sa ":") && boomflow_cm_contains_char(sb ":"))
            let((pa pb ok i)
                pa = boomflow_cm_split_colon(sa)
                pb = boomflow_cm_split_colon(sb)
                if(length(pa) != length(pb) then nil
                    else
                        ok = t
                        for(i 0 length(pa) - 1
                            when(ok && !boomflow_cm_values_equal_depth(nth(i pa) nth(i pb) depth + 1) ok = nil)
                        )
                        ok
                )
            )
        )
        (t nil)
    )
)
)

procedure( boomflow_cm_values_equal(a b)
    boomflow_cm_values_equal_depth(a b 0)
)

procedure( boomflow_cm_numeric_conflict(a b)
let((sa sb qa qb na nb ua ub fa fb ca cb)
    sa = boomflow_cm_trim(if(stringp(a) then a else ""))
    sb = boomflow_cm_trim(if(stringp(b) then b else ""))
    qa = boomflow_cm_split_scalar_qty(sa)
    qb = boomflow_cm_split_scalar_qty(sb)
    if(qa && qb then
        na = car(qa)
        nb = car(qb)
        ua = boomflow_cm_unit_key(nth(1 qa))
        ub = boomflow_cm_unit_key(nth(1 qb))
        if(ua == ub then
            abs(na - nb) >= 0.0001000001
        else
            fa = boomflow_cm_length_factor(ua)
            fb = boomflow_cm_length_factor(ub)
            if(fa != nil && fb != nil then
                ca = na * fa
                cb = nb * fb
                abs(ca - cb) > 0.0001 * max(max(abs(ca) abs(cb)) 0.000000000001)
            else
                abs(na - nb) >= 0.0001000001
            )
        )
    else nil
)
)
)

procedure( boomflow_cm_value_conflicts_depth(a b depth)
let((sa sb)
    sa = if(stringp(a) then boomflow_cm_trim(a) else "")
    sb = if(stringp(b) then boomflow_cm_trim(b) else "")
    cond(
        (boomflow_cm_values_equal_depth(sa sb depth) nil)
        (boomflow_cm_boolean_conflict(sa sb) t)
        ((depth < 3 && boomflow_cm_contains_char(sa ":") && boomflow_cm_contains_char(sb ":"))
            let((pa pb conflict i)
                pa = boomflow_cm_split_colon(sa)
                pb = boomflow_cm_split_colon(sb)
                conflict = nil
                if(length(pa) == length(pb) then
                    for(i 0 length(pa) - 1
                        when(!conflict && boomflow_cm_value_conflicts_depth(nth(i pa) nth(i pb) depth + 1) conflict = t)
                    )
                )
                conflict
            )
        )
        (t boomflow_cm_numeric_conflict(sa sb))
    )
)
)

procedure( boomflow_cm_value_conflicts(a b)
    boomflow_cm_value_conflicts_depth(a b 0)
)

procedure( boomflow_cm_contains_char(str ch)
let((found i)
    found = nil
    when(stringp(str) && stringp(ch)
        for(i 1 strlen(str)
            when(!found && substring(str i 1) == ch
                found = t
            )
        )
    )
    found
)
)

procedure( boomflow_cm_has_design()
let((ret)
    ret = errset(axlDBGetDesign() nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_cm_current_design_name()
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

procedure( boomflow_cm_drawing_path()
let((ret path)
    path = ""
    ret = errset(axlGetDrawingName() nil)
    when(ret && stringp(car(ret)) && car(ret) != ""
        path = car(ret)
    )
    when(path == ""
        ret = errset(axlDBGetDesign()->name nil)
        when(ret && stringp(car(ret)) && rexMatchp("\\." car(ret))
            path = car(ret)
        )
    )
    path
)
)

procedure( boomflow_cm_design_units_info()
let((info units accuracy dbuperuu)
    units = "mils"
    accuracy = 2
    dbuperuu = 1000
    info = car(errset(axlDBGetDesignUnits() nil))
    when(listp(info)
        when(stringp(nth(0 info)) units = nth(0 info))
        when(numberp(nth(1 info)) accuracy = fix(nth(1 info)))
        when(numberp(nth(2 info)) && nth(2 info) > 0 dbuperuu = fix(nth(2 info)))
    )
    list(units accuracy dbuperuu)
)
)

procedure( boomflow_cm_design_modified()
let((dsn)
    dsn = axlDBGetDesign()
    if(dsn && car(errset(dsn->modified nil)) then t else nil)
)
)

procedure( boomflow_cm_glob_rec(pat str p s)
let((pl sl)
    pl = strlen(pat)
    sl = strlen(str)
    cond(
        ((p > pl) && (s > sl) t)
        ((p > pl) nil)
        ((substring(pat p 1) == "*")
            if(boomflow_cm_glob_rec(pat str p + 1 s) then
                t
            else if(s <= sl then
                boomflow_cm_glob_rec(pat str p s + 1)
            else
                nil
            )
        )
        )
        ((s > sl) nil)
        ((substring(pat p 1) == "?"
            || upperCase(substring(pat p 1)) == upperCase(substring(str s 1)))
            boomflow_cm_glob_rec(pat str p + 1 s + 1)
        )
        (t nil)
    )
)
)

procedure( boomflow_cm_glob_match(pat str)
    boomflow_cm_glob_rec(upperCase(pat) upperCase(str) 1 1)
)

; -- Property / database helpers --------------------------------------------

procedure( boomflow_cm_get_prop(props targetName)
let((found pair)
    found = nil
    when(listp(props)
        foreach(pair props
            when(listp(pair) && upperCase(sprintf(nil "%s" car(pair))) == upperCase(targetName)
                found = cadr(pair)
            )
        )
    )
    found
)
)

procedure( boomflow_cm_prop_str(obj propName)
let((props val)
    props = car(errset(axlDBGetProperties(obj) nil))
    val = boomflow_cm_get_prop(props propName)
    if(val == nil then "" else boomflow_cm_val_to_str(val))
)
)

procedure( boomflow_cm_prop_present(obj propName)
let((props val found)
    props = car(errset(axlDBGetProperties(obj) nil))
    found = nil
    when(listp(props)
        foreach(pair props
            when(listp(pair) && upperCase(sprintf(nil "%s" car(pair))) == upperCase(propName)
                found = t
            )
        )
    )
    found
)
)

procedure( boomflow_cm_set_prop(obj propName propVal)
let((addRes props got)
    addRes = errset(axlDBAddProp(list(obj) list(propName propVal)) nil)
    props = car(errset(axlDBGetProperties(obj) nil))
    got = boomflow_cm_get_prop(props propName)
    if(got != nil && upperCase(boomflow_cm_val_to_str(got)) == upperCase(propVal) then t else nil)
)
)

procedure( boomflow_cm_delete_prop(obj propName)
prog((delRes props got)
    unless(boomflow_cm_prop_present(obj propName)
        return(nil)
    )
    delRes = errset(axlDBDeleteProp(list(obj) list(propName)) nil)
    props = car(errset(axlDBGetProperties(obj) nil))
    got = boomflow_cm_get_prop(props propName)
    return(if(got == nil then t else nil))
)
)

procedure( boomflow_cm_find_netclass(name)
let((dsn classes found ncName)
    found = nil
    dsn = axlDBGetDesign()
    classes = car(errset(dsn->netclass nil))
    when(listp(classes) && stringp(name) && name != ""
        foreach(nc classes
            when(nc && !found
                ncName = boomflow_cm_as_str(car(errset(nc->name nil)))
                when(upperCase(ncName) == upperCase(name)
                    found = nc
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_net_map()
let((dsn nets out netName)
    out = nil
    dsn = axlDBGetDesign()
    nets = car(errset(dsn->nets nil))
    when(listp(nets)
        foreach(n nets
            when(n
                netName = boomflow_cm_as_str(car(errset(n->name nil)))
                when(netName != ""
                    out = cons(list(upperCase(netName) n) out)
                )
            )
        )
    )
    out
)
)

procedure( boomflow_cm_alist_get(key pairs)
let((found)
    found = nil
    when(listp(pairs)
        foreach(pair pairs
            when(!found && pair && equal(car(pair) key)
                found = pair
            )
        )
    )
    found
)
)

procedure( boomflow_cm_find_net(name netMap)
let((pair)
    pair = boomflow_cm_alist_get(upperCase(boomflow_cm_trim(name)) netMap)
    if(pair then cadr(pair) else nil)
)
)

procedure( boomflow_cm_net_names()
let((dsn nets out netName)
    out = nil
    dsn = axlDBGetDesign()
    nets = car(errset(dsn->nets nil))
    when(listp(nets)
        foreach(n nets
            when(n
                netName = boomflow_cm_as_str(car(errset(n->name nil)))
                when(netName != "" out = cons(netName out))
            )
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_route_layers()
let((layers out layerName)
    out = nil
    layers = car(errset(axlSubclassRoute() nil))
    when(listp(layers)
        foreach(layer layers
            layerName = boomflow_cm_as_str(layer)
            when(layerName != "" out = cons(layerName out))
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_actual_layer(name layers)
let((found)
    found = nil
    when(stringp(name) && listp(layers)
        foreach(layer layers
            when(!found && upperCase(layer) == upperCase(name)
                found = layer
            )
        )
    )
    found
)
)

procedure( boomflow_cm_name_list_upper(values)
let((out)
    out = nil
    when(listp(values)
        foreach(value values
            let((s)
                s = boomflow_cm_upper_trim(boomflow_cm_as_str(value))
                when(s != "" && !member(s out) out = cons(s out))
            )
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_domain_names(domainSym)
let((raw out nm)
    out = nil
    raw = car(errset(cond(
        ((domainSym == 'physical) axlCnsList('physical))
        ((domainSym == 'spacing) axlCnsList('spacing))
        ((domainSym == 'electrical) axlCnsList('electrical))
        (t nil)
    ) nil))
    when(listp(raw)
        foreach(item raw
            nm = boomflow_cm_as_str(item)
            when(nm != "" && !member(nm out) out = cons(nm out))
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_cset_exists(domainSym name)
    member(upperCase(name) boomflow_cm_name_list_upper(boomflow_cm_domain_names(domainSym)))
)

procedure( boomflow_cm_domain_locked(domainSym)
let((res)
    res = errset(axlCNSIsLockedDomain(domainSym) nil)
    if(res && car(res) then t else nil)
)
)

procedure( boomflow_cm_cset_locked(domainSym name)
let((res)
    res = errset(axlCNSIsCsetLocked(domainSym name) nil)
    if(res && car(res) then t else nil)
)
)

procedure( boomflow_cm_locked_csets(domainSym)
let((names out nm)
    out = nil
    names = boomflow_cm_domain_names(domainSym)
    foreach(nm names
        when(boomflow_cm_cset_locked(domainSym nm)
            out = cons(nm out)
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_constraint_name(sym)
    cond(
        (symbolp(sym) sprintf(nil "%s" sym))
        (stringp(sym) sym)
        (t boomflow_cm_as_str(sym))
    )
)

procedure( boomflow_cm_constraint_symbol(name syms)
let((found sym nm target)
    found = nil
    target = upperCase(boomflow_cm_trim(name))
    when(listp(syms) && target != ""
        foreach(sym syms
            when(!found
                nm = upperCase(boomflow_cm_constraint_name(sym))
                when(nm == target
                    found = sym
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_sym_value(sym)
    if(symbolp(sym) then sym else stringToSymbol(boomflow_cm_as_str(sym)))
)

procedure( boomflow_cm_cns_entries(csetName layer domainSym cnsSymList)
let((getter res raw out pair symName val)
    out = nil
    getter = if(domainSym == 'physical then 'axlCNSGetPhysical else 'axlCNSGetSpacing)
    when(getd(getter)
        res = errset(
            if(domainSym == 'physical then
                axlCNSGetPhysical(csetName layer nil t)
            else
                axlCNSGetSpacing(csetName layer nil t))
            nil
        )
        raw = if(res then car(res) else nil)
        when(listp(raw)
            foreach(pair raw
                when(listp(pair)
                    symName = car(pair)
                    val = if(cadr(pair) == nil && length(pair) < 2 then "" else boomflow_cm_normalize_unit_value(boomflow_cm_val_to_str(cadr(pair))))
                    when(symName != nil
                        out = cons(list(symName val) out)
                    )
                )
            )
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_entry_value(entries name)
let((found pair target nm)
    found = nil
    target = upperCase(boomflow_cm_trim(name))
    when(listp(entries)
        foreach(pair entries
            when(!found && listp(pair) && length(pair) >= 2
                nm = upperCase(boomflow_cm_constraint_name(car(pair)))
                when(nm == target
                    found = nth(1 pair)
                )
            )
        )
    )
    if(found == nil then nil else found)
)
)

procedure( boomflow_cm_cset_layers_json(csetName domainSym routeLayers)
let((parts layerEntries entries partsVals layer valuesJson entry nm val)
    parts = nil
    routeLayers = if(listp(routeLayers) then routeLayers else boomflow_cm_route_layers())
    foreach(layer routeLayers
        entries = boomflow_cm_cns_entries(csetName layer domainSym nil)
        partsVals = nil
        when(listp(entries)
            foreach(entry entries
                nm = boomflow_cm_constraint_name(car(entry))
                val = nth(1 entry)
                when(nm != "" && !(domainSym == 'physical && lowerCase(nm) == "vias")
                    partsVals = cons(boomflow_cm_obj(list(
                        boomflow_cm_kv_str("name" nm)
                        boomflow_cm_kv_str("value" if(stringp(val) then val else boomflow_cm_val_to_str(val)))
                    )) partsVals)
                )
            )
        )
        when(partsVals
            parts = cons(boomflow_cm_obj(list(
                boomflow_cm_kv_str("layer" layer)
                boomflow_cm_kv_raw("values" boomflow_cm_arr(partsVals))
            )) parts)
        )
    )
    boomflow_cm_arr(parts)
)
)

procedure( boomflow_cm_cset_vias_json(csetName)
let((res vias)
    vias = nil
    when(getd('axlCnsGetViaList)
        res = errset(axlCnsGetViaList(csetName) nil)
        vias = if(res then car(res) else nil)
    )
    boomflow_cm_str_arr(if(listp(vias) then mapcar(lambda((v) boomflow_cm_constraint_name(v)) vias) else nil))
)
)

procedure( boomflow_cm_ecset_symbols()
let((res syms out sym)
    out = nil
    res = errset(axlCNSEcsetValueGet(nil) nil)
    syms = if(res then car(res) else nil)
    when(listp(syms)
        foreach(sym syms
            out = cons(sym out)
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_ecset_symbols_json(syms)
let((parts sym)
    parts = nil
    foreach(sym syms
        parts = cons(boomflow_cm_json_str_raw(boomflow_cm_constraint_name(sym)) parts)
    )
    boomflow_cm_arr(parts)
)
)

procedure( boomflow_cm_ecset_modes_available()
let((res modes)
    modes = nil
    when(getd('axlCNSEcsetModeGet)
        res = errset(axlCNSEcsetModeGet(nil) nil)
        modes = if(res then car(res) else nil)
    )
    if(listp(modes) && modes then t else nil)
)
)

procedure( boomflow_cm_find_ecset_dbid(name)
let((dsn ecsets found nm ec)
    found = nil
    dsn = axlDBGetDesign()
    ecsets = car(errset(dsn->ecsets nil))
    when(listp(ecsets) && stringp(name) && name != ""
        foreach(ec ecsets
            when(ec && !found
                nm = boomflow_cm_as_str(car(errset(ec->name nil)))
                when(upperCase(nm) == upperCase(name)
                    found = ec
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_ecset_resolve_target(name)
let((dbid)
    dbid = nil
    when(getd('axlCNSEcsetGet)
        dbid = car(errset(axlCNSEcsetGet(name) nil))
    )
    if(dbid then dbid else name)
)
)

procedure( boomflow_cm_ecset_values(csetName)
let((target res raw out pair symName val)
    out = nil
    target = boomflow_cm_ecset_resolve_target(csetName)
    res = errset(axlCNSEcsetValueGet(target 'all t) nil)
    raw = if(res then car(res) else nil)
    when(raw == nil && target != csetName
        res = errset(axlCNSEcsetValueGet(csetName 'all t) nil)
        raw = if(res then car(res) else nil)
    )
    when(listp(raw)
        foreach(pair raw
            when(listp(pair)
                symName = car(pair)
                val = if(listp(pair) then cadr(pair) else cdr(pair))
                when(symName != nil && val != nil
                    out = cons(list(symName boomflow_cm_val_to_str(val)) out)
                )
            )
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_ecset_resolve_symbol(name syms)
let((found sym nm target)
    found = nil
    target = upperCase(boomflow_cm_trim(name))
    when(listp(syms) && target != ""
        foreach(sym syms
            when(!found
                nm = upperCase(boomflow_cm_constraint_name(sym))
                when(nm == target found = sym)
            )
        )
        when(!found && (target == "IMPEDANCE_RULE" || target == "IMPEDANCE")
            foreach(sym syms
                when(!found
                    nm = upperCase(boomflow_cm_constraint_name(sym))
                    when(nm == "IMPEDANCE" || nm == "IMPEDANCE_RULE" found = sym)
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_ec_check_ok(ret)
    cond(
        (ret == t t)
        ((stringp(ret) && upperCase(boomflow_cm_trim(ret)) == "T") t)
        ((listp(ret) && car(ret) == t) t)
        ((ret && !stringp(ret) && !listp(ret) && ret != nil) t)
        (t nil)
    )
)

procedure( boomflow_cm_ec_check_message(ret)
    cond(
        ((stringp(ret) && upperCase(boomflow_cm_trim(ret)) != "T") ret)
        ((listp(ret) && stringp(cadr(ret))) cadr(ret))
        ((listp(ret) && stringp(car(ret)) && car(ret) != t) car(ret))
        (t "")
    )
)

procedure( boomflow_cm_netclass_domain_names(nc)
let((out)
    out = nil
    when(car(errset(nc->physical nil)) out = cons("physical" out))
    when(car(errset(nc->spacing nil)) out = cons("spacing" out))
    when(car(errset(nc->electrical nil)) out = cons("electrical" out))
    reverse(out)
)
)

procedure( boomflow_cm_netclass_members(nc)
let((members out item nm objType nonNet)
    out = nil
    nonNet = 0
    members = car(errset(nc->groupMembers nil))
    when(listp(members)
        foreach(item members
            nm = boomflow_cm_as_str(car(errset(item->name nil)))
            objType = upperCase(boomflow_cm_as_str(car(errset(item->objType nil))))
            when(nm != ""
                if(objType == "" || objType == "NET" then
                    out = cons(nm out)
                else
                    nonNet = nonNet + 1
                )
            )
        )
    )
    list(reverse(out) nonNet)
)
)

procedure( boomflow_cm_netclasses_json()
let((dsn classes parts nc props name phys spacing electrical members physCset spacingCset elecCset domains detail)
    parts = nil
    dsn = axlDBGetDesign()
    classes = car(errset(dsn->netclass nil))
    when(listp(classes)
        foreach(nc classes
            when(nc
                name = boomflow_cm_as_str(car(errset(nc->name nil)))
                props = car(errset(axlDBGetProperties(nc) nil))
                phys = if(car(errset(nc->physical nil)) then t else nil)
                spacing = if(car(errset(nc->spacing nil)) then t else nil)
                electrical = if(car(errset(nc->electrical nil)) then t else nil)
                detail = boomflow_cm_netclass_members(nc)
                members = nth(0 detail)
                physCset = boomflow_cm_prop_str(nc "PHYSICAL_CONSTRAINT_SET")
                spacingCset = boomflow_cm_prop_str(nc "SPACING_CONSTRAINT_SET")
                elecCset = boomflow_cm_prop_str(nc "ELECTRICAL_CONSTRAINT_SET")
                domains = nil
                when(phys domains = cons("physical" domains))
                when(spacing domains = cons("spacing" domains))
                when(electrical domains = cons("electrical" domains))
                parts = cons(boomflow_cm_obj(list(
                    boomflow_cm_kv_str("name" name)
                    boomflow_cm_kv_bool("physical" phys)
                    boomflow_cm_kv_bool("spacing" spacing)
                    boomflow_cm_kv_bool("electrical" electrical)
                    boomflow_cm_kv_raw("domains" boomflow_cm_str_arr(reverse(domains)))
                    boomflow_cm_kv_raw("members" boomflow_cm_str_arr(members))
                    boomflow_cm_kv_num("nonNetMemberCount" nth(1 detail))
                    boomflow_cm_kv_str("physicalCset" physCset)
                    boomflow_cm_kv_str("spacingCset" spacingCset)
                    boomflow_cm_kv_str("electricalCset" elecCset)
                )) parts)
            )
        )
    )
    boomflow_cm_arr(parts)
)
)

procedure( boomflow_cm_table_class_name(ref)
    cond(
        (stringp(ref) ref)
        (symbolp(ref) sprintf(nil "%s" ref))
        (ref boomflow_cm_as_str(car(errset(ref->name nil))))
        (t "")
    )
)

procedure( boomflow_cm_class_tables_json()
let((res tables parts tbl c1 c2 cset c1Name c2Name found ignored kind)
    parts = nil
    ignored = 0
    res = errset(axlCnsClassTableFind('classClass) nil)
    tables = if(res then car(res) else nil)
    when(listp(tables)
        foreach(tbl tables
            when(tbl
                c1 = car(errset(tbl->netclass1 nil))
                c2 = car(errset(tbl->netclass2 nil))
                cset = boomflow_cm_constraint_name(car(errset(tbl->spacing nil)))
                c1Name = boomflow_cm_table_class_name(c1)
                c2Name = boomflow_cm_table_class_name(c2)
                when(c1Name != "" && c2Name != ""
                    parts = cons(boomflow_cm_obj(list(
                        boomflow_cm_kv_str("class1" c1Name)
                        boomflow_cm_kv_str("class2" c2Name)
                        boomflow_cm_kv_str("spacingCset" cset)
                    )) parts)
                )
            )
        )
    )
    foreach(kind list('classRegion 'classClassRegion)
        res = errset(axlCnsClassTableFind(kind) nil)
        tbl = if(res then car(res) else nil)
        when(listp(tbl) ignored = ignored + length(tbl))
    )
    list(boomflow_cm_arr(parts) ignored)
)
)

procedure( boomflow_cm_diffpairs_json()
let((dsn pairs parts dp name userDefined nets xnets xn sub n nm posNet negNet physCset spacingCset)
    parts = nil
    dsn = axlDBGetDesign()
    pairs = car(errset(dsn->diffpair nil))
    when(listp(pairs)
        foreach(dp pairs
            when(dp
                name = boomflow_cm_as_str(car(errset(dp->name nil)))
                userDefined = if(car(errset(dp->userDefined nil)) then t else nil)
                nets = nil
                xnets = car(errset(dp->groupMembers nil))
                when(listp(xnets)
                    foreach(xn xnets
                        sub = car(errset(xn->groupMembers nil))
                        when(listp(sub)
                            foreach(n sub
                                nm = boomflow_cm_as_str(car(errset(n->name nil)))
                                when(nm != "" && !member(nm nets) nets = cons(nm nets))
                            )
                        )
                    )
                )
                nets = reverse(nets)
                posNet = ""
                negNet = ""
                when(length(nets) >= 2
                    foreach(n nets
                        when(posNet == "" && boomflow_cm_contains_char(n "+") posNet = n)
                        when(negNet == "" && boomflow_cm_contains_char(n "-") negNet = n)
                    )
                    when(posNet == "" posNet = nth(0 nets))
                    when(negNet == "" || upperCase(negNet) == upperCase(posNet)
                        if(upperCase(nth(0 nets)) != upperCase(posNet) then negNet = nth(0 nets)
                            else if(length(nets) >= 2 then negNet = nth(1 nets) else negNet = ""))
                    )
                )
                physCset = boomflow_cm_prop_str(dp "PHYSICAL_CONSTRAINT_SET")
                spacingCset = boomflow_cm_prop_str(dp "SPACING_CONSTRAINT_SET")
                when(name != ""
                    parts = cons(boomflow_cm_obj(list(
                        boomflow_cm_kv_str("name" name)
                        boomflow_cm_kv_str("posNet" posNet)
                        boomflow_cm_kv_str("negNet" negNet)
                        boomflow_cm_kv_bool("userDefined" userDefined)
                        boomflow_cm_kv_str("physicalCset" physCset)
                        boomflow_cm_kv_str("spacingCset" spacingCset)
                    )) parts)
                )
            )
        )
    )
    boomflow_cm_arr(parts)
)
)

procedure( boomflow_cm_count_nets_with_props()
let((names res lst item nm prop)
    names = nil
    foreach(prop list("PHYSICAL_CONSTRAINT_SET" "SPACING_CONSTRAINT_SET" "ELECTRICAL_CONSTRAINT_SET")
        res = errset(axlSelectByProperty("net" prop) nil)
        lst = if(res then car(res) else nil)
        when(listp(lst)
            foreach(item lst
                nm = if(stringp(item) then item else boomflow_cm_as_str(car(errset(item->name nil))))
                when(nm != "" && !member(nm names) names = cons(nm names))
            )
        )
    )
    length(names)
)
)

; -- Context ---------------------------------------------------------------

procedure( boomflow_CM_GetCurrent()
prog((dsn designName designPath unitsInfo readOnly modified routeLayers
     physNames spaceNames elecNames ecSyms physConstraints spacingConstraints
     physParts spaceParts elecParts layers csetName entriesJson viasJson csetsJson
     ecParts ecName ecValues lockedDomains lockedPhys lockedSpace lockedElec
     parts classInfo diffPairCount netCount netPropCount ignoredClassTables)
    unless(boomflow_cm_has_design()
        return(boomflow_cm_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    designName = boomflow_cm_current_design_name()
    designPath = boomflow_cm_drawing_path()
    unitsInfo = boomflow_cm_design_units_info()
    readOnly = if(car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
    modified = boomflow_cm_design_modified()
    routeLayers = boomflow_cm_route_layers()
    physNames = boomflow_cm_domain_names('physical)
    spaceNames = boomflow_cm_domain_names('spacing)
    elecNames = boomflow_cm_domain_names('electrical)
    ecSyms = boomflow_cm_ecset_symbols()

    physConstraints = car(errset(axlCNSGetPhysical(nil nil nil) nil))
    when(!listp(physConstraints) physConstraints = nil)
    spacingConstraints = car(errset(axlCNSGetSpacing(nil nil nil) nil))
    when(!listp(spacingConstraints) spacingConstraints = nil)

    physParts = nil
    foreach(csetName physNames
        entriesJson = boomflow_cm_cset_layers_json(csetName 'physical routeLayers)
        viasJson = boomflow_cm_cset_vias_json(csetName)
        physParts = cons(boomflow_cm_obj(list(
            boomflow_cm_kv_str("name" csetName)
            boomflow_cm_kv_raw("layers" entriesJson)
            boomflow_cm_kv_raw("vias" viasJson)
        )) physParts)
    )
    spaceParts = nil
    foreach(csetName spaceNames
        entriesJson = boomflow_cm_cset_layers_json(csetName 'spacing routeLayers)
        spaceParts = cons(boomflow_cm_obj(list(
            boomflow_cm_kv_str("name" csetName)
            boomflow_cm_kv_raw("layers" entriesJson)
        )) spaceParts)
    )
    ecParts = nil
    foreach(ecName elecNames
        let((vals partsVals entry nm)
            partsVals = nil
            vals = boomflow_cm_ecset_values(ecName)
            foreach(entry vals
                nm = boomflow_cm_constraint_name(car(entry))
                when(nm != ""
                    partsVals = cons(boomflow_cm_obj(list(
                        boomflow_cm_kv_str("name" nm)
                        boomflow_cm_kv_str("value" nth(1 entry))
                    )) partsVals)
                )
            )
            ecParts = cons(boomflow_cm_obj(list(
                boomflow_cm_kv_str("name" ecName)
                boomflow_cm_kv_raw("values" boomflow_cm_arr(partsVals))
            )) ecParts)
        )
    )

    lockedDomains = nil
    foreach(dom list('physical 'spacing 'sameNet 'electrical)
        when(boomflow_cm_domain_locked(dom)
            lockedDomains = cons(lowerCase(sprintf(nil "%s" dom)) lockedDomains)
        )
    )
    lockedPhys = boomflow_cm_locked_csets('physical)
    lockedSpace = boomflow_cm_locked_csets('spacing)
    lockedElec = boomflow_cm_locked_csets('electrical)

    classInfo = boomflow_cm_class_tables_json()
    diffPairCount = 0
    let((dp)
        dp = car(errset(dsn->diffpair nil))
        when(listp(dp) diffPairCount = length(dp))
    )
    netCount = 0
    let((nets)
        nets = car(errset(dsn->nets nil))
        when(listp(nets) netCount = length(nets))
    )
    netPropCount = boomflow_cm_count_nets_with_props()
    ignoredClassTables = nth(1 classInfo)

    parts = list(
        boomflow_cm_kv_bool("ok" t)
        boomflow_cm_kv_str("designName" designName)
        boomflow_cm_kv_str("designPath" designPath)
        boomflow_cm_kv_str("units" nth(0 unitsInfo))
        boomflow_cm_kv_num("accuracy" nth(1 unitsInfo))
        boomflow_cm_kv_bool("readOnly" readOnly)
        boomflow_cm_kv_bool("designModified" modified)
        boomflow_cm_kv_raw("capabilities" boomflow_cm_obj(list(
            boomflow_cm_kv_bool("physicalApi" if(getd('axlCNSGetPhysical) && getd('axlCNSSetPhysical) && getd('axlCNSCreate) then t else nil))
            boomflow_cm_kv_bool("spacingApi" if(getd('axlCNSGetSpacing) && getd('axlCNSSetSpacing) && getd('axlCNSCreate) then t else nil))
            boomflow_cm_kv_bool("electricalApi" if(getd('axlCNSEcsetValueGet) && getd('axlCNSEcsetValueSet) && getd('axlCNSEcsetValueCheck) && getd('axlCNSEcsetCreate) then t else nil))
            boomflow_cm_kv_bool("netClassApi" if(getd('axlNetClassCreate) && getd('axlNetClassAdd) && getd('axlNetClassRemove) && getd('axlNetClassGet) then t else nil))
            boomflow_cm_kv_bool("classTableApi" if(getd('axlCnsClassTableCreate) && getd('axlCnsClassTableSeek) && getd('axlCnsClassTableFind) then t else nil))
            boomflow_cm_kv_bool("diffPairApi" if(getd('axlDiffPair) && getd('axlDiffPairAuto) && getd('axlDiffPairDBID) then t else nil))
            boomflow_cm_kv_bool("cnsMapApi" if(getd('axlCNSMapClear) && getd('axlCNSMapUpdate) then t else nil))
            boomflow_cm_kv_bool("highSpeed" if(getd('axlCNSEcsetValueGet) && getd('axlCNSEcsetValueSet) && getd('axlCNSEcsetValueCheck) && getd('axlCNSEcsetModeGet) && listp(ecSyms) && boomflow_cm_ecset_modes_available() then t else nil))
        )))
        boomflow_cm_kv_raw("physicalConstraints" boomflow_cm_str_arr(mapcar(lambda((s) boomflow_cm_constraint_name(s)) physConstraints)))
        boomflow_cm_kv_raw("spacingConstraints" boomflow_cm_str_arr(mapcar(lambda((s) boomflow_cm_constraint_name(s)) spacingConstraints)))
        boomflow_cm_kv_raw("electricalConstraints" boomflow_cm_ecset_symbols_json(ecSyms))
        boomflow_cm_kv_raw("layers" boomflow_cm_str_arr(routeLayers))
        boomflow_cm_kv_raw("physicalCsets" boomflow_cm_arr(physParts))
        boomflow_cm_kv_raw("spacingCsets" boomflow_cm_arr(spaceParts))
        boomflow_cm_kv_raw("electricalCsets" boomflow_cm_arr(ecParts))
        boomflow_cm_kv_raw("netClasses" boomflow_cm_netclasses_json())
        boomflow_cm_kv_raw("classTables" nth(0 classInfo))
        boomflow_cm_kv_raw("diffPairs" boomflow_cm_diffpairs_json())
        boomflow_cm_kv_num("diffPairCount" diffPairCount)
        boomflow_cm_kv_num("netCount" netCount)
        boomflow_cm_kv_num("netWithPropsCount" netPropCount)
        boomflow_cm_kv_num("ignoredClassTableCount" ignoredClassTables)
        boomflow_cm_kv_raw("lockedDomains" boomflow_cm_str_arr(lockedDomains))
        boomflow_cm_kv_raw("lockedPhysicalCsets" boomflow_cm_str_arr(lockedPhys))
        boomflow_cm_kv_raw("lockedSpacingCsets" boomflow_cm_str_arr(lockedSpace))
        boomflow_cm_kv_raw("lockedElectricalCsets" boomflow_cm_str_arr(lockedElec))
        boomflow_cm_kv_bool("drcOutOfDate" if(car(errset(dsn->drcState nil)) == t then nil else t))
    )
    return(boomflow_cm_obj(parts))
)
)

; -- Pattern matching -------------------------------------------------------

procedure( boomflow_CM_MatchPatterns(patternsList)
prog((dsn nets netNames patterns patParts pat netName matched unionNames seen partList results)
    unless(boomflow_cm_has_design()
        return(boomflow_cm_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    nets = car(errset(dsn->nets nil))
    netNames = nil
    when(listp(nets)
        foreach(n nets
            when(n
                let((nm)
                    nm = boomflow_cm_as_str(car(errset(n->name nil)))
                    when(nm != "" netNames = cons(nm netNames))
                )
            )
        )
    )
    netNames = reverse(netNames)
    patParts = nil
    unionNames = nil
    when(listp(patternsList)
        foreach(pat patternsList
            matched = nil
            when(stringp(pat) && boomflow_cm_trim(pat) != ""
                foreach(netName netNames
                    when(boomflow_cm_glob_match(boomflow_cm_trim(pat) netName)
                        matched = cons(netName matched)
                        unless(member(netName unionNames) unionNames = cons(netName unionNames))
                    )
                )
            )
            matched = reverse(matched)
            patParts = cons(boomflow_cm_obj(list(
                boomflow_cm_kv_str("pattern" if(stringp(pat) then pat else ""))
                boomflow_cm_kv_num("count" length(matched))
                boomflow_cm_kv_raw("matchedNets" boomflow_cm_str_arr(matched))
            )) patParts)
        )
    )
    return(boomflow_cm_obj(list(
        boomflow_cm_kv_bool("ok" t)
        boomflow_cm_kv_raw("patterns" boomflow_cm_arr(patParts))
        boomflow_cm_kv_raw("matchedNets" boomflow_cm_str_arr(reverse(unionNames)))
        boomflow_cm_kv_num("count" length(unionNames))
    )))
)
)

; -- Apply: Physical / Spacing CSets ----------------------------------------

procedure( boomflow_cm_apply_cset(item domainSym categoryName routeLayers)
prog((name layers vias action created warnings notes errors mismatches fields cleared
      domainLabel domainUpper cnSymbols layerEntry layerName actualLayer valuesList
      targetNames beforeEntries afterEntries defaultEntries viasBefore viasAfter
      changedLocal targetVias existingVias res v ok entry cName cVal cSym symValue targetVia
      beforeVal afterVal nm defaultVal zeroFields status setter layerErrBefore)
    name = boomflow_cm_upper_trim(nth(0 item))
    layers = nth(1 item)
    vias = if(domainSym == 'physical then nth(2 item) else nil)
    domainLabel = if(domainSym == 'physical then "physical" else "spacing")
    domainUpper = upperCase(domainLabel)
    warnings = nil
    notes = nil
    errors = nil
    mismatches = nil
    fields = nil
    cleared = nil
    action = "update"
    created = nil
    changedLocal = nil
    zeroFields = if(domainSym == 'physical then list("width_max" "dp_neck_gap" "dp_primary_gap" "necklength_max") else nil)
    setter = if(domainSym == 'physical then 'axlCNSSetPhysical else 'axlCNSSetSpacing)

    unless(getd(setter)
        return(boomflow_cm_result_json(categoryName name "failed" action nil "Allegro constraint setter API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(boomflow_cm_domain_locked(domainSym) || boomflow_cm_cset_locked(domainSym name)
        return(boomflow_cm_result_json(categoryName name "skipped" "skip" nil strcat(domainUpper " constraint domain or CSet '" name "' is locked; skipped.") warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    unless((listp(layers) && layers) || (domainSym == 'physical && listp(vias) && vias)
        return(boomflow_cm_result_json(categoryName name "failed" action nil "No layer constraint values or vias were provided." warnings notes fields mismatches cleared nil nil nil 0 0))
    )

    cnSymbols = if(domainSym == 'physical then car(errset(axlCNSGetPhysical(nil nil nil) nil)) else car(errset(axlCNSGetSpacing(nil nil nil) nil)))
    unless(listp(cnSymbols) && cnSymbols cnSymbols = nil)
    routeLayers = if(listp(routeLayers) then routeLayers else boomflow_cm_route_layers())

    if(!boomflow_cm_cset_exists(domainSym name) then
        action = "create"
        res = errset(axlCNSCreate(domainSym name nil) nil)
        v = if(res then car(res) else nil)
        unless(v
            return(boomflow_cm_result_json(categoryName name "failed" action nil strcat("axlCNSCreate failed for " domainLabel " CSet '" name "'.") warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        unless(boomflow_cm_cset_exists(domainSym name)
            return(boomflow_cm_result_json(categoryName name "failed" action nil strcat("Created " domainLabel " CSet '" name "' could not be verified.") warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        created = t
    else
        action = "update"
    )

    when(listp(layers)
    foreach(layerEntry layers
        when(listp(layerEntry)
            layerName = boomflow_cm_trim(nth(0 layerEntry))
            valuesList = nth(1 layerEntry)
            actualLayer = boomflow_cm_actual_layer(layerName routeLayers)
            if(!actualLayer then
                errors = cons(strcat("Layer '" layerName "' does not exist on the active design.") errors)
            else
                layerErrBefore = length(errors)
                beforeEntries = boomflow_cm_cns_entries(name actualLayer domainSym cnSymbols)
                targetNames = nil
                when(listp(valuesList)
                    foreach(cv valuesList
                        when(listp(cv)
                            cName = boomflow_cm_trim(nth(0 cv))
                            cVal = boomflow_cm_trim(nth(1 cv))
                            when(cName != ""
                                if(domainSym == 'physical && lowerCase(cName) == "vias" then
                                    notes = cons(strcat("Layer value " layerName "/" cName " ignored; vias are configured in the CSet vias list.") notes)
                                else
                                    cSym = boomflow_cm_constraint_symbol(cName cnSymbols)
                                    when(!cSym && listp(cnSymbols) && cnSymbols
                                        errors = cons(strcat("Unsupported " domainLabel " constraint '" cName "'.") errors)
                                    )
                                    when(cSym || !listp(cnSymbols) || !cnSymbols
                                        unless(cSym cSym = stringToSymbol(cName))
                                        unless(member(upperCase(cName) targetNames)
                                            targetNames = cons(upperCase(cName) targetNames)
                                        )
                                        beforeVal = boomflow_cm_entry_value(beforeEntries cName)
                                        unless(beforeVal beforeVal = "")
                                        symValue = boomflow_cm_parse_value(cVal)
                                        res = errset(if(domainSym == 'physical then axlCNSSetPhysical(name actualLayer boomflow_cm_sym_value(cSym) symValue) else axlCNSSetSpacing(name actualLayer boomflow_cm_sym_value(cSym) symValue)) nil)
                                        ok = if(res && car(res) then t else nil)
                                        if(ok then
                                            changedLocal = t
                                            unless(boomflow_cm_values_equal(beforeVal cVal)
                                                fields = cons(boomflow_cm_change_obj(strcat(layerName "/" cName) beforeVal boomflow_cm_bool_canonical(cVal)) fields)
                                            )
                                        else
                                            errors = cons(strcat("axlCNSSet" if(domainSym == 'physical then "Physical" else "Spacing") " failed for " layerName "/" cName ".") errors)
                                        )
                                    )
                                )
                            )
                        )
                    )
                )
                when(length(errors) == layerErrBefore
                afterEntries = boomflow_cm_cns_entries(name actualLayer domainSym cnSymbols)
                foreach(entry afterEntries
                    when(listp(entry) && length(entry) >= 2
                        nm = boomflow_cm_constraint_name(car(entry))
                        unless(member(upperCase(nm) targetNames) || (domainSym == 'physical && lowerCase(nm) == "vias")
                            beforeVal = boomflow_cm_val_to_str(nth(1 entry))
                            cond(
                                ((!listp(cnSymbols) || !cnSymbols)
                                    warnings = cons(strcat("Unlisted constraint " layerName "/" nm " left unchanged (runtime symbol list unavailable).") warnings)
                                )
                                ((domainSym == 'physical && member(boomflow_cm_trim(lowerCase(nm)) zeroFields))
                                    if(boomflow_cm_values_equal(beforeVal "0") then
                                        notes = cons(strcat("Unlisted " layerName "/" nm " already 0.") notes)
                                    else
                                        res = errset(axlCNSSetPhysical(name actualLayer boomflow_cm_sym_value(car(entry)) 0.0) nil)
                                        if(res && car(res) then
                                            changedLocal = t
                                            cleared = cons(strcat(layerName "/" nm) cleared)
                                            fields = cons(boomflow_cm_change_obj(strcat(layerName "/" nm) beforeVal "0") fields)
                                            notes = cons(strcat("Reset unlisted " layerName "/" nm " to 0.") notes)
                                        else
                                            warnings = cons(strcat("Could not reset unlisted " layerName "/" nm " to 0.") warnings)
                                        )
                                    )
                                )
                                (t
                                    defaultEntries = boomflow_cm_cns_entries("" actualLayer domainSym cnSymbols)
                                    defaultVal = boomflow_cm_entry_value(defaultEntries nm)
                                    if(defaultVal != nil then
                                        if(boomflow_cm_values_equal(defaultVal beforeVal) then
                                            notes = cons(strcat("Unlisted " layerName "/" nm " already matches DEFAULT.") notes)
                                        else
                                            res = errset(if(domainSym == 'physical then axlCNSSetPhysical(name actualLayer boomflow_cm_sym_value(car(entry)) boomflow_cm_parse_value(defaultVal)) else axlCNSSetSpacing(name actualLayer boomflow_cm_sym_value(car(entry)) boomflow_cm_parse_value(defaultVal))) nil)
                                            if(res && car(res) then
                                                changedLocal = t
                                                cleared = cons(strcat(layerName "/" nm) cleared)
                                                fields = cons(boomflow_cm_change_obj(strcat(layerName "/" nm) beforeVal defaultVal) fields)
                                                notes = cons(strcat("Reset unlisted " layerName "/" nm " to DEFAULT.") notes)
                                            else
                                                warnings = cons(strcat("Could not reset unlisted " layerName "/" nm " to DEFAULT.") warnings)
                                            )
                                        )
                                    else
                                        warnings = cons(strcat("Unlisted constraint " layerName "/" nm " left unchanged (no per-field delete API).") warnings)
                                    )
                                )
                            )
                        )
                    )
                )
                when(listp(valuesList)
                    foreach(cv valuesList
                        when(listp(cv)
                            cName = boomflow_cm_trim(nth(0 cv))
                            cVal = boomflow_cm_trim(nth(1 cv))
                            when(cName != "" && !(domainSym == 'physical && lowerCase(cName) == "vias")
                                afterVal = boomflow_cm_entry_value(afterEntries cName)
                                unless(afterVal afterVal = "")
                                unless(boomflow_cm_values_equal(afterVal cVal)
                                    mismatches = cons(boomflow_cm_mismatch_obj(strcat(layerName "/" cName) cVal afterVal) mismatches)
                                )
                            )
                        )
                    )
                )
            )
        )
    )
    )
    )

    when(domainSym == 'physical && getd('axlCnsGetViaList) && !errors
        viasBefore = car(errset(axlCnsGetViaList(name) nil))
        unless(listp(viasBefore) viasBefore = nil)
        targetVias = boomflow_cm_name_list_upper(vias)
        foreach(existingVias viasBefore
            unless(member(upperCase(boomflow_cm_as_str(existingVias)) targetVias)
                if(getd('axlCnsDeleteVia) then
                    res = errset(axlCnsDeleteVia(name existingVias) nil)
                    if(res && car(res) then
                        changedLocal = t
                        notes = cons(strcat("Removed via '" boomflow_cm_as_str(existingVias) "' from " name ".") notes)
                    else
                        warnings = cons(strcat("Failed to remove via '" boomflow_cm_as_str(existingVias) "' from " name ".") warnings)
                    )
                else
                    warnings = cons("Via delete API is unavailable; existing vias were not cleared." warnings)
                )
            )
        )
        foreach(targetVia targetVias
            unless(member(targetVia boomflow_cm_name_list_upper(viasBefore))
                if(getd('axlCnsAddVia) then
                    res = errset(axlCnsAddVia(name targetVia) nil)
                    if(res && car(res) then
                        changedLocal = t
                        notes = cons(strcat("Added via '" targetVia "' to " name ".") notes)
                    else
                        warnings = cons(strcat("Failed to add via '" targetVia "' to " name ".") warnings)
                    )
                else
                    warnings = cons("Via add API is unavailable; target vias were not added." warnings)
                )
            )
        )
        viasAfter = car(errset(axlCnsGetViaList(name) nil))
        unless(listp(viasAfter) viasAfter = nil)
        unless(equal(boomflow_cm_name_list_upper(viasBefore) boomflow_cm_name_list_upper(viasAfter))
            let((bText aText)
                bText = buildString(reverse(boomflow_cm_name_list_upper(viasBefore)) ",")
                aText = buildString(reverse(boomflow_cm_name_list_upper(viasAfter)) ",")
                fields = cons(boomflow_cm_change_obj(strcat(name "/vias") if(bText == "" then "(none)" else bText) if(aText == "" then "(none)" else aText)) fields)
            )
        )
    )

    status = if(errors then "failed" else if(mismatches then "partial" else "applied"))
    when(errors status = "failed")
    fields = reverse(fields)
    mismatches = reverse(mismatches)
    cleared = reverse(cleared)
    warnings = reverse(warnings)
    notes = reverse(notes)
    errors = reverse(errors)
    return(boomflow_cm_result_json(categoryName name status action created
        buildString(errors ";")
        warnings notes fields mismatches cleared nil nil nil 0 0))
)
)

; -- Apply: Electrical CSet -------------------------------------------------

procedure( boomflow_cm_apply_electrical(item)
prog((name values clearAll action created warnings notes errors mismatches fields cleared
      ecSyms beforeEntries afterEntries existing entries
      entry cName cVal sym symValue res ok beforeVal afterVal afterAll nm
      targetSymbols status v ecTarget afterText requestedText
      chk chkVal chkMsg targetSym isTarget doClear)
    name = boomflow_cm_upper_trim(nth(0 item))
    values = nth(1 item)
    warnings = nil
    notes = nil
    errors = nil
    mismatches = nil
    fields = nil
    cleared = nil
    action = "update"
    created = nil
    targetSymbols = nil
    clearAll = if(values == nil then t else nil)

    unless(getd('axlCNSEcsetValueGet) && getd('axlCNSEcsetValueSet) && getd('axlCNSEcsetValueCheck)
        return(boomflow_cm_result_json("electrical_cset" name "failed" action nil
            "Allegro Electrical CSet API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(boomflow_cm_domain_locked('electrical) || boomflow_cm_cset_locked('electrical name)
        return(boomflow_cm_result_json("electrical_cset" name "skipped" "skip" nil
            strcat("Electrical constraint domain or CSet '" name "' is locked; skipped.")
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    unless(listp(values) || clearAll
        return(boomflow_cm_result_json("electrical_cset" name "failed" action nil
            "No electrical constraint values were provided." warnings notes fields mismatches cleared nil nil nil 0 0))
    )

    ecSyms = boomflow_cm_ecset_symbols()
    when(!listp(ecSyms) ecSyms = nil)

    ; Validate every requested value before creating or modifying anything.
    unless(clearAll
        unless(listp(ecSyms) && ecSyms
            return(boomflow_cm_result_json("electrical_cset" name "failed" action nil
                "Runtime electrical constraint list is unavailable; cannot resolve electrical constraints."
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        foreach(cv values
            when(listp(cv)
                cName = boomflow_cm_trim(nth(0 cv))
                cVal = boomflow_cm_trim(nth(1 cv))
                when(cName != ""
                    if(cVal == "" then
                        errors = cons(strcat("Electrical constraint '" cName "' value cannot be empty.") errors)
                    else
                        sym = boomflow_cm_ecset_resolve_symbol(cName ecSyms)
                        if(!sym then
                            errors = cons(strcat("Unsupported electrical constraint '" cName "'.") errors)
                        else
                            unless(member(sym targetSymbols) targetSymbols = cons(sym targetSymbols))
                            chk = errset(axlCNSEcsetValueCheck(sym cVal) nil)
                            chkVal = if(chk then car(chk) else nil)
                            unless(boomflow_cm_ec_check_ok(chkVal)
                                chkMsg = boomflow_cm_ec_check_message(chkVal)
                                errors = cons(strcat("axlCNSEcsetValueCheck rejected " cName "='" cVal "'" if(chkMsg != "" then strcat(": " chkMsg) else ".")) errors)
                            )
                        )
                    )
                )
            )
        )
        when(errors
            return(boomflow_cm_result_json("electrical_cset" name "failed" action nil
                buildString(reverse(errors) ";") warnings notes fields mismatches cleared nil nil nil 0 0))
        )
    )

    existing = boomflow_cm_cset_exists('electrical name)
    unless(existing
        action = "create"
        res = errset(axlCNSEcsetCreate(name) nil)
        v = if(res then car(res) else nil)
        unless(v
            return(boomflow_cm_result_json("electrical_cset" name "failed" action nil
                strcat("axlCNSEcsetCreate failed for '" name "'.")
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        created = t
    )
    ecTarget = boomflow_cm_ecset_resolve_target(name)
    when(!ecTarget ecTarget = name)
    beforeEntries = boomflow_cm_ecset_values(name)

    unless(clearAll
        foreach(cv values
            when(listp(cv)
                cName = boomflow_cm_trim(nth(0 cv))
                cVal = boomflow_cm_trim(nth(1 cv))
                when(cName != ""
                    sym = boomflow_cm_ecset_resolve_symbol(cName ecSyms)
                    if(!sym then
                        errors = cons(strcat("Unsupported electrical constraint '" cName "'.") errors)
                    else
                        symValue = cVal
                        beforeVal = boomflow_cm_entry_value(beforeEntries cName)
                        beforeVal = if(beforeVal == nil then "" else boomflow_cm_val_to_str(beforeVal))
                        requestedText = boomflow_cm_bool_canonical(symValue)
                        res = errset(axlCNSEcsetValueSet(ecTarget sym symValue) nil)
                        ok = if(res && car(res) then t else nil)
                        if(ok then
                            unless(boomflow_cm_values_equal(beforeVal symValue)
                                fields = cons(boomflow_cm_change_obj(cName boomflow_cm_bool_canonical(beforeVal) requestedText) fields)
                            )
                        else
                            errors = cons(strcat("axlCNSEcsetValueSet failed for " cName "='" symValue "'.") errors)
                        )
                    )
                )
            )
        )
    )

    ; Clear unlisted constraints only when all requested writes are clean.
    unless(errors
        afterAll = boomflow_cm_ecset_values(name)
        foreach(entry afterAll
            when(listp(entry)
                nm = boomflow_cm_constraint_name(car(entry))
                sym = car(entry)
                doClear = nil
                targetSym = nil
                if(clearAll then
                    doClear = t
                else
                    when(listp(ecSyms) && ecSyms
                        targetSym = boomflow_cm_ecset_resolve_symbol(nm ecSyms)
                    )
                    cond(
                        ((!targetSym)
                            warnings = cons(strcat("Could not resolve electrical constraint '" nm "' while clearing; left unchanged.") warnings)
                        )
                        ((!member(targetSym targetSymbols))
                            doClear = t
                        )
                    )
                )
                when(doClear
                    beforeVal = boomflow_cm_entry_value(afterAll nm)
                    beforeVal = if(beforeVal == nil then "" else boomflow_cm_val_to_str(beforeVal))
                    res = errset(axlCNSEcsetValueSet(ecTarget sym nil) nil)
                    ok = if(res && car(res) then t else nil)
                    unless(ok
                        res = errset(axlCNSEcsetValueSet(ecTarget sym "") nil)
                        ok = if(res && car(res) then t else nil)
                    )
                    if(ok then
                        cleared = cons(nm cleared)
                        fields = cons(boomflow_cm_change_obj(nm boomflow_cm_bool_canonical(beforeVal) "") fields)
                        notes = cons(strcat("Cleared unlisted electrical constraint " nm ".") notes)
                    else
                        warnings = cons(strcat("Could not clear unlisted electrical constraint " nm ".") warnings)
                    )
                )
            )
        )
    )

    ; Readback verification for requested values.
    when(!clearAll
        afterEntries = boomflow_cm_ecset_values(name)
        foreach(cv values
            when(listp(cv)
                cName = boomflow_cm_trim(nth(0 cv))
                cVal = boomflow_cm_trim(nth(1 cv))
                when(cName != "" && listp(ecSyms) && ecSyms
                    let((sym afterRaw)
                        sym = boomflow_cm_ecset_resolve_symbol(cName ecSyms)
                        when(sym
                            afterRaw = boomflow_cm_entry_value(afterEntries cName)
                            if(afterRaw == nil then
                                afterRaw = boomflow_cm_entry_value(afterEntries boomflow_cm_constraint_name(sym))
                            )
                            afterText = if(afterRaw == nil then "" else boomflow_cm_val_to_str(afterRaw))
                            requestedText = boomflow_cm_bool_canonical(cVal)
                            unless(boomflow_cm_values_equal(afterText cVal)
                                if(boomflow_cm_value_conflicts(afterText cVal) then
                                    mismatches = cons(boomflow_cm_mismatch_obj(cName requestedText afterText) mismatches)
                                else
                                    warnings = cons(strcat("Electrical constraint " cName " readback value '" afterText "' differs in formatting from requested '" cVal "'.") warnings)
                                )
                            )
                        )
                    )
                )
            )
        )
    )

    ; Remove a newly created ECSet if a runtime write failed, restoring prior state.
    when(created && errors
        let((delRes)
            delRes = errset(axlCNSEcsetDelete(name) nil)
            if(boomflow_cm_cset_exists('electrical name) then
                warnings = cons(strcat("Newly created electrical CSet '" name "' could not be removed after failure.") warnings)
            else
                created = nil
                fields = nil
                cleared = nil
                mismatches = nil
                notes = cons(strcat("Removed newly created electrical CSet '" name "' after failure.") notes)
            )
        )
    )

    status = if(errors then "failed" else if(mismatches then "partial" else "applied"))
    fields = reverse(fields)
    mismatches = reverse(mismatches)
    cleared = reverse(cleared)
    warnings = reverse(warnings)
    notes = reverse(notes)
    errors = reverse(errors)
    return(boomflow_cm_result_json("electrical_cset" name status action created
        buildString(errors ";")
        warnings notes fields mismatches cleared nil nil nil 0 0))
)
)

; -- Apply: NetClass --------------------------------------------------------

procedure( boomflow_cm_apply_netclass(item netMap)
prog((name domainsList physCset spacingCset elecCset matchedNets syncMembers
      nc existing action created warnings notes errors fields mismatches removed added moved
      domains symbols d ncName existingDomains ok res props
      targetUpper targetNames targetName keptNames directMembers nm objType existingUpper
      needSync addedList movedList removedList
      netName netDbid oldCls oldClsName oldClasses oldClsItem oldClsNameTmp
      physProp spacingProp elecProp beforeVal propsToApply propVal propName
      changedLocal status v)
    name = boomflow_cm_upper_trim(nth(0 item))
    domainsList = nth(1 item)
    physCset = boomflow_cm_upper_trim(nth(2 item))
    spacingCset = boomflow_cm_upper_trim(nth(3 item))
    elecCset = boomflow_cm_upper_trim(nth(4 item))
    matchedNets = nth(5 item)
    syncMembers = nth(6 item)
    warnings = nil
    notes = nil
    errors = nil
    fields = nil
    mismatches = nil
    removed = nil
    added = nil
    moved = nil
    addedList = nil
    movedList = nil
    removedList = nil
    action = "update"
    created = nil
    changedLocal = nil

    unless(getd('axlNetClassCreate) && getd('axlNetClassAdd) && getd('axlNetClassRemove) && getd('axlNetClassGet)
        return(boomflow_cm_result_json("netclass" name "failed" action nil
            "Allegro NetClass API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(!listp(domainsList) || !domainsList
        return(boomflow_cm_result_json("netclass" name "failed" action nil
            "NetClass has no domains." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    foreach(d domainsList
        when(boomflow_cm_domain_locked(stringToSymbol(lowerCase(boomflow_cm_as_str(d))))
            return(boomflow_cm_result_json("netclass" name "skipped" "skip" nil
                strcat("Constraint domain '" boomflow_cm_as_str(d) "' is locked; NetClass skipped.")
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
    )

    nc = boomflow_cm_find_netclass(name)
    if(nc then
        existingDomains = boomflow_cm_netclass_domain_names(nc)
        let((sortedT sortedE)
            sortedT = sortDomainList(domainsList)
            sortedE = sortDomainList(existingDomains)
            unless(equal(sortedT sortedE)
                return(boomflow_cm_result_json("netclass" name "conflict" "conflict" nil
                    strcat("Existing NetClass '" name "' domains (" buildString(reverse(sortedE) ",") ") differ from template domains (" buildString(reverse(sortedT) ",") "); domains cannot be changed in 17.4.")
                    warnings notes fields mismatches cleared nil nil nil 0 0))
            )
        )
    else
        action = "create"
        created = t
        symbols = nil
        foreach(d domainsList
            symbols = cons(stringToSymbol(lowerCase(boomflow_cm_as_str(d))) symbols)
        )
        res = errset(axlNetClassCreate(name symbols) nil)
        v = if(res then car(res) else nil)
        unless(v
            return(boomflow_cm_result_json("netclass" name "failed" action created
                strcat("axlNetClassCreate failed for '" name "'.")
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        nc = v
        changedLocal = t
    )

    ; CSet binding properties
    foreach(pair list(
        list("PHYSICAL_CONSTRAINT_SET" physCset)
        list("SPACING_CONSTRAINT_SET" spacingCset)
        list("ELECTRICAL_CONSTRAINT_SET" elecCset)
    )
        propName = nth(0 pair)
        propVal = nth(1 pair)
        props = car(errset(axlDBGetProperties(nc) nil))
        beforeVal = boomflow_cm_prop_str(nc propName)
        if(propVal == "" then
            when(beforeVal != ""
                if(boomflow_cm_delete_prop(nc propName) then
                    changedLocal = t
                    fields = cons(boomflow_cm_change_obj(propName beforeVal "") fields)
                else
                    warnings = cons(strcat("Could not remove " propName " from NetClass " name ".") warnings)
                )
            )
        else
            unless(boomflow_cm_values_equal(beforeVal propVal)
                if(boomflow_cm_set_prop(nc propName propVal) then
                    changedLocal = t
                    fields = cons(boomflow_cm_change_obj(propName beforeVal propVal) fields)
                else
                    errors = cons(strcat("Failed to bind " propName "=" propVal " on NetClass " name ".") errors)
                )
            )
        )
    )

    ; Member synchronization
    targetUpper = nil
    targetNames = nil
    when(listp(matchedNets)
        foreach(itemN matchedNets
            let((nm)
                nm = boomflow_cm_trim(boomflow_cm_as_str(itemN))
                unless(nm == "" || member(upperCase(nm) targetUpper)
                    targetUpper = cons(upperCase(nm) targetUpper)
                    targetNames = cons(nm targetNames)
                )
            )
        )
    )
    targetUpper = reverse(targetUpper)
    targetNames = reverse(targetNames)
    keptNames = nil
    if(syncMembers then
        ; Existing direct members
        let((members memberObj mName mType)
            members = car(errset(nc->groupMembers nil))
            when(listp(members)
                foreach(memberObj members
                    mName = boomflow_cm_as_str(car(errset(memberObj->name nil)))
                    mType = upperCase(boomflow_cm_as_str(car(errset(memberObj->objType nil))))
                    when(mName != ""
                        if(mType == "NET" || mType == "" then
                            if(member(upperCase(mName) targetUpper) then
                                keptNames = cons(memberObj keptNames)
                            else
                                let((rmRes)
                                    rmRes = errset(axlNetClassRemove(nc memberObj) nil)
                                    if(rmRes && car(rmRes) then
                                        removedList = cons(mName removedList)
                                        changedLocal = t
                                    else
                                        warnings = cons(strcat("Could not remove member '" mName "' from NetClass " name ".") warnings)
                                    )
                                )
                            )
                        else
                            notes = cons(strcat("Existing non-net member '" mName "' (" mType ") left unchanged.") notes)
                        )
                    )
                )
            )
        )
        existingUpper = nil
        let((members memberObj mName mType)
            members = car(errset(nc->groupMembers nil))
            when(listp(members)
                foreach(memberObj members
                    mName = boomflow_cm_as_str(car(errset(memberObj->name nil)))
                    mType = upperCase(boomflow_cm_as_str(car(errset(memberObj->objType nil))))
                    when(mName != "" && (mType == "NET" || mType == "")
                        existingUpper = cons(upperCase(mName) existingUpper)
                    )
                )
            )
        )
        foreach(targetName targetNames
            let((netDbid needAdd oldClasses domainsSym)
                netDbid = boomflow_cm_find_net(targetName netMap)
                if(!netDbid then
                    warnings = cons(strcat("Matched net '" targetName "' was not found on the design.") warnings)
                else
                    needAdd = if(member(upperCase(targetName) existingUpper) then nil else t)
                    oldClasses = nil
                    foreach(d domainsList
                        domainsSym = stringToSymbol(lowerCase(boomflow_cm_as_str(d)))
                        let((oldCls)
                            oldCls = car(errset(axlNetClassGet(netDbid domainsSym nil) nil))
                            when(oldCls && oldCls != nc
                                unless(member(oldCls oldClasses) oldClasses = cons(oldCls oldClasses))
                            )
                        )
                    )
                    when(oldClasses needAdd = t)
                    foreach(oldClsItem oldClasses
                        let((rmRes oldName)
                            oldName = boomflow_cm_as_str(car(errset(oldClsItem->name nil)))
                            rmRes = errset(axlNetClassRemove(oldClsItem netDbid) nil)
                            if(rmRes && car(rmRes) then
                                unless(member(targetName movedList)
                                    movedList = cons(targetName movedList)
                                )
                                changedLocal = t
                            else
                                errors = cons(strcat("Failed to move net '" targetName "' out of NetClass '" oldName "'.") errors)
                            )
                        )
                    )
                    when(needAdd
                        let((addRes)
                            addRes = errset(axlNetClassAdd(nc netDbid) nil)
                            if(addRes && car(addRes) then
                                unless(oldClasses
                                    addedList = cons(targetName addedList)
                                )
                                changedLocal = t
                            else
                                errors = cons(strcat("Failed to add net '" targetName "' to NetClass '" name "' (it may belong to another class in a requested domain).") errors)
                            )
                        )
                    )
                )
            )
        )
    else
        when(listp(matchedNets) && length(matchedNets) == 0
            notes = cons("Member synchronization skipped (0 matched networks)." notes)
        )
        notes = cons("Member synchronization skipped (no rules or disabled by preflight)." notes)
    )

    fields = reverse(fields)
    warnings = reverse(warnings)
    notes = reverse(notes)
    errors = reverse(errors)
    addedList = reverse(addedList)
    movedList = reverse(movedList)
    removedList = reverse(removedList)
    status = if(errors then "failed" else if(warnings then "partial" else "applied"))
    ; Read count of matched nets from targetUpper if list provided
    let((matchedCount)
        matchedCount = if(listp(targetUpper) then length(targetUpper) else if(listp(matchedNets) then length(matchedNets) else 0))
        return(boomflow_cm_result_json("netclass" name status action created
            buildString(errors ";")
            warnings notes fields mismatches nil addedList movedList removedList matchedCount 0))
    )
)
)

; Helper: sort domain strings (case-insensitive) into list in ascending order.
procedure( sortDomainList(domainsList)
let((out d inserted)
    out = nil
    when(listp(domainsList)
        foreach(d domainsList
            inserted = nil
            let((before after cur)
                before = nil
                after = out
                while(after && listp(after) && !inserted
                    cur = car(after)
                    if(alphalessp(lowerCase(boomflow_cm_as_str(d)) lowerCase(boomflow_cm_as_str(cur))) then
                        inserted = t
                    else
                        before = cons(cur before)
                        after = cdr(after)
                    )
                )
                when(inserted
                    out = append(reverse(before) cons(d after))
                )
                unless(inserted
                    out = append(out list(d))
                )
            )
        )
    )
    out
)
)

; -- Apply: Class-Class spacing --------------------------------------------

procedure( boomflow_cm_apply_classclass(item)
prog((class1 class2 spacingCset warnings notes errors fields mismatches action created
      nc1 nc2 existing res v ok tbl readback beforeVal status)
    class1 = boomflow_cm_upper_trim(nth(0 item))
    class2 = boomflow_cm_upper_trim(nth(1 item))
    spacingCset = boomflow_cm_upper_trim(nth(2 item))
    warnings = nil
    notes = nil
    errors = nil
    fields = nil
    mismatches = nil
    action = "update"
    created = nil
    unless(getd('axlCnsClassTableCreate) && getd('axlCnsClassTableSeek)
        return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "failed" action nil
            "Allegro Class-Class table API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(boomflow_cm_domain_locked('spacing)
        return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "skipped" "skip" nil
            "Spacing constraint domain is locked; Class-Class entry skipped."
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    nc1 = boomflow_cm_find_netclass(class1)
    nc2 = boomflow_cm_find_netclass(class2)
    if(!nc1 || !nc2 then
        return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "skipped" "skip" nil
            strcat("Referenced NetClass '" if(!nc1 then class1 else class2) "' does not exist.")
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    unless(boomflow_cm_cset_exists('spacing spacingCset)
        return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "skipped" "skip" nil
            strcat("Spacing CSet '" spacingCset "' does not exist; entry skipped to avoid auto-creating a CSet.")
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    existing = car(errset(axlCnsClassTableSeek(nc1 nc2 nil) nil))
    tbl = existing
    beforeVal = ""
    if(existing then
        action = "update"
        beforeVal = boomflow_cm_constraint_name(car(errset(existing->spacing nil)))
        unless(boomflow_cm_values_equal(beforeVal spacingCset)
            ; Same-name Class-Class is an in-place upsert through Create.
            res = errset(axlCnsClassTableCreate(nc1 nc2 nil 'spacing spacingCset) nil)
            v = if(res then car(res) else nil)
            unless(v
                return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "failed" action nil
                    strcat("axlCnsClassTableCreate upsert failed for " class1 " <-> " class2 ".")
                    warnings notes fields mismatches cleared nil nil nil 0 0))
            )
            tbl = v
        )
    else
        action = "create"
        res = errset(axlCnsClassTableCreate(nc1 nc2 nil 'spacing spacingCset) nil)
        v = if(res then car(res) else nil)
        unless(v
            return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) "failed" action created
                strcat("axlCnsClassTableCreate failed for " class1 " <-> " class2 ".")
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        tbl = v
        created = t
    )
    readback = ""
    when(tbl
        readback = boomflow_cm_constraint_name(car(errset(tbl->spacing nil)))
    )
    when(readback == ""
        let((foundTbl)
            foundTbl = car(errset(axlCnsClassTableSeek(nc1 nc2 nil) nil))
            when(foundTbl readback = boomflow_cm_constraint_name(car(errset(foundTbl->spacing nil))))
        )
    )
    unless(boomflow_cm_values_equal(readback spacingCset)
        mismatches = cons(boomflow_cm_mismatch_obj("spacing" spacingCset readback) mismatches)
    )
    when(created || !boomflow_cm_values_equal(beforeVal spacingCset)
        fields = cons(boomflow_cm_change_obj("spacing" beforeVal spacingCset) fields)
    )
    when(!created && boomflow_cm_values_equal(beforeVal spacingCset)
        notes = cons("Class-Class entry already matches the template spacing CSet." notes)
    )
    status = if(mismatches then "partial" else "applied")
    return(boomflow_cm_result_json("class_class" strcat(class1 "-" class2) status action created ""
        warnings notes reverse(fields) reverse(mismatches) nil nil nil nil 0 0))
)
)

; -- Apply: Differential pairs ----------------------------------------------

procedure( boomflow_cm_apply_dp_auto(item netMap)
prog((prefix posSuffix negSuffix physCset spacingCset warnings notes errors fields mismatches
      action created res ret count dbids dbid props propsApplied status vLabel beforeVal)
    prefix = boomflow_cm_as_str(nth(0 item))
    posSuffix = boomflow_cm_as_str(nth(1 item))
    negSuffix = boomflow_cm_as_str(nth(2 item))
    physCset = boomflow_cm_upper_trim(nth(3 item))
    spacingCset = boomflow_cm_upper_trim(nth(4 item))
    warnings = nil
    notes = nil
    errors = nil
    fields = nil
    mismatches = nil
    action = "bind"
    created = nil
    vLabel = strcat("AUTO:" prefix posSuffix "/" negSuffix)
    unless(getd('axlDiffPairAuto)
        return(boomflow_cm_result_json("diff_pair_auto" vLabel "failed" action nil
            "Allegro differential pair API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(physCset != "" && !boomflow_cm_cset_exists('physical physCset)
        warnings = cons(strcat("Physical CSet '" physCset "' does not exist; binding skipped.") warnings)
        physCset = ""
    )
    when(spacingCset != "" && !boomflow_cm_cset_exists('spacing spacingCset)
        warnings = cons(strcat("Spacing CSet '" spacingCset "' does not exist; binding skipped.") warnings)
        spacingCset = ""
    )
    res = errset(axlDiffPairAuto(prefix posSuffix negSuffix t) nil)
    ret = if(res then car(res) else nil)
    count = 0
    dbids = nil
    cond(
        (numberp(ret) count = fix(ret))
        (listp(ret)
            when(numberp(car(ret)) count = fix(car(ret)))
            dbids = cadr(ret)
            when(listp(dbids) count = length(dbids))
        )
        (t count = 0)
    )
    if(count <= 0 then
        warnings = cons("No nets matched this differential pair auto rule." warnings)
        return(boomflow_cm_result_json("diff_pair_auto" vLabel "skipped" "skip" nil ""
            warnings notes fields mismatches cleared nil nil nil count 0))
    )
    unless(dbids && listp(dbids) && (physCset != "" || spacingCset != "")
        when(physCset != "" || spacingCset != ""
            warnings = cons("Diff pair dbids were not returned; CSet binding was skipped." warnings)
        )
    )
    when(dbids && listp(dbids)
        foreach(dbid dbids
            when(dbid
                unless(physCset == ""
                    beforeVal = boomflow_cm_prop_str(dbid "PHYSICAL_CONSTRAINT_SET")
                    unless(boomflow_cm_values_equal(beforeVal physCset)
                        if(boomflow_cm_set_prop(dbid "PHYSICAL_CONSTRAINT_SET" physCset) then
                            fields = cons(boomflow_cm_change_obj("PHYSICAL_CONSTRAINT_SET" beforeVal physCset) fields)
                        else
                            warnings = cons(strcat("Failed to bind PHYSICAL_CONSTRAINT_SET=" physCset " on auto diff pair.") warnings)
                        )
                    )
                )
                unless(spacingCset == ""
                    beforeVal = boomflow_cm_prop_str(dbid "SPACING_CONSTRAINT_SET")
                    unless(boomflow_cm_values_equal(beforeVal spacingCset)
                        if(boomflow_cm_set_prop(dbid "SPACING_CONSTRAINT_SET" spacingCset) then
                            fields = cons(boomflow_cm_change_obj("SPACING_CONSTRAINT_SET" beforeVal spacingCset) fields)
                        else
                            warnings = cons(strcat("Failed to bind SPACING_CONSTRAINT_SET=" spacingCset " on auto diff pair.") warnings)
                        )
                    )
                )
            )
        )
    )
    created = t
    fields = reverse(fields)
    warnings = reverse(warnings)
    status = if(warnings then "partial" else "applied")
    return(boomflow_cm_result_json("diff_pair_auto" vLabel status action created "" warnings notes fields mismatches nil nil nil nil count 0))
)
)

procedure( boomflow_cm_apply_dp_explicit(item netMap)
prog((name posNet negNet physCset spacingCset warnings notes errors fields mismatches
      action created existing res ret targetDb posDbid negDbid userDefined readback status beforeVal)
    name = boomflow_cm_upper_trim(nth(0 item))
    posNet = boomflow_cm_trim(nth(1 item))
    negNet = boomflow_cm_trim(nth(2 item))
    physCset = boomflow_cm_upper_trim(nth(3 item))
    spacingCset = boomflow_cm_upper_trim(nth(4 item))
    warnings = nil
    notes = nil
    errors = nil
    fields = nil
    mismatches = nil
    action = "update"
    created = nil
    unless(getd('axlDiffPair) && getd('axlDiffPairDBID)
        return(boomflow_cm_result_json("diff_pair_explicit" name "failed" action nil
            "Allegro differential pair API is unavailable." warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    posDbid = boomflow_cm_find_net(posNet netMap)
    negDbid = boomflow_cm_find_net(negNet netMap)
    if(!posDbid || !negDbid then
        return(boomflow_cm_result_json("diff_pair_explicit" name "skipped" "skip" nil
            strcat("Net '" if(!posDbid then posNet else negNet) "' was not found on the design.")
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    when(physCset != "" && !boomflow_cm_cset_exists('physical physCset)
        warnings = cons(strcat("Physical CSet '" physCset "' does not exist; binding skipped.") warnings)
        physCset = ""
    )
    when(spacingCset != "" && !boomflow_cm_cset_exists('spacing spacingCset)
        warnings = cons(strcat("Spacing CSet '" spacingCset "' does not exist; binding skipped.") warnings)
        spacingCset = ""
    )
    existing = car(errset(axlDiffPairDBID(name) nil))
    if(existing then
        userDefined = car(errset(existing->userDefined nil))
        unless(userDefined
            return(boomflow_cm_result_json("diff_pair_explicit" name "skipped" "skip" nil
                "Existing differential pair was not user-defined (model-created) and cannot be modified."
                warnings notes fields mismatches cleared nil nil nil 0 0))
        )
        action = "update"
        res = errset(axlDiffPair(existing posDbid negDbid) nil)
        ret = if(res then car(res) else nil)
    else
        action = "create"
        res = errset(axlDiffPair(name posDbid negDbid) nil)
        ret = if(res then car(res) else nil)
    )
    unless(ret
        return(boomflow_cm_result_json("diff_pair_explicit" name "failed" action created
            strcat("axlDiffPair failed for differential pair '" name "'.")
            warnings notes fields mismatches cleared nil nil nil 0 0))
    )
    created = if(action == "create" then t else nil)
    targetDb = car(errset(axlDiffPairDBID(name) nil))
    unless(targetDb targetDb = ret)
    unless(physCset == ""
        beforeVal = boomflow_cm_prop_str(targetDb "PHYSICAL_CONSTRAINT_SET")
        unless(boomflow_cm_values_equal(beforeVal physCset)
            unless(boomflow_cm_set_prop(targetDb "PHYSICAL_CONSTRAINT_SET" physCset)
                warnings = cons(strcat("Failed to bind PHYSICAL_CONSTRAINT_SET=" physCset " on diff pair " name ".") warnings)
            )
            when(boomflow_cm_values_equal(boomflow_cm_prop_str(targetDb "PHYSICAL_CONSTRAINT_SET") physCset)
                fields = cons(boomflow_cm_change_obj("PHYSICAL_CONSTRAINT_SET" beforeVal physCset) fields)
            )
        )
    )
    unless(spacingCset == ""
        beforeVal = boomflow_cm_prop_str(targetDb "SPACING_CONSTRAINT_SET")
        unless(boomflow_cm_values_equal(beforeVal spacingCset)
            unless(boomflow_cm_set_prop(targetDb "SPACING_CONSTRAINT_SET" spacingCset)
                warnings = cons(strcat("Failed to bind SPACING_CONSTRAINT_SET=" spacingCset " on diff pair " name ".") warnings)
            )
            when(boomflow_cm_values_equal(boomflow_cm_prop_str(targetDb "SPACING_CONSTRAINT_SET") spacingCset)
                fields = cons(boomflow_cm_change_obj("SPACING_CONSTRAINT_SET" beforeVal spacingCset) fields)
            )
        )
    )
    readback = boomflow_cm_as_str(car(errset(targetDb->name nil)))
    unless(boomflow_cm_values_equal(readback name)
        mismatches = cons(boomflow_cm_mismatch_obj("name" name readback) mismatches)
    )
    status = if(mismatches then "partial" else if(warnings then "partial" else "applied"))
    return(boomflow_cm_result_json("diff_pair_explicit" name status action created "" warnings notes reverse(fields) reverse(mismatches) nil nil nil nil 0 0))
)
)

; -- Apply main -------------------------------------------------------------

procedure( boomflow_CM_Apply(physList spacingList elecList ncList ccList autoList explicitList refreshDrc)
prog((dsn designName designPath readOnly routeLayers netMap results resultJson
      mapCleared warnings notes fields mismatches cleared changed
      drcRes drcCount drcOk drcState drcOutOfDate modified
      drcJson items parts okOut)
    unless(boomflow_cm_has_design()
        return(boomflow_cm_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    readOnly = if(car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
    when(readOnly
        return(boomflow_cm_json_err("The current design is read-only."))
    )
    designName = boomflow_cm_current_design_name()
    designPath = boomflow_cm_drawing_path()
    routeLayers = boomflow_cm_route_layers()
    netMap = boomflow_cm_net_map()
    results = nil
    changed = nil

    when(getd('axlCNSMapClear) && getd('axlCNSMapUpdate)
        mapCleared = errset(axlCNSMapClear() nil)
        unless(boomflow_cm_errset_value_ok(mapCleared)
            warnings = cons("axlCNSMapClear returned nil or failed." warnings)
        )
    )

    when(listp(physList)
        foreach(item physList
            resultJson = boomflow_cm_apply_cset(item 'physical "physical_cset" routeLayers)
            results = cons(resultJson results)
        )
    )
    when(listp(spacingList)
        foreach(item spacingList
            resultJson = boomflow_cm_apply_cset(item 'spacing "spacing_cset" routeLayers)
            results = cons(resultJson results)
        )
    )
    when(listp(elecList)
        foreach(item elecList
            resultJson = boomflow_cm_apply_electrical(item)
            results = cons(resultJson results)
        )
    )
    when(listp(ncList)
        foreach(item ncList
            resultJson = boomflow_cm_apply_netclass(item netMap)
            results = cons(resultJson results)
        )
    )
    when(listp(ccList)
        foreach(item ccList
            resultJson = boomflow_cm_apply_classclass(item)
            results = cons(resultJson results)
        )
    )
    when(listp(autoList)
        foreach(item autoList
            resultJson = boomflow_cm_apply_dp_auto(item netMap)
            results = cons(resultJson results)
        )
    )
    when(listp(explicitList)
        foreach(item explicitList
            resultJson = boomflow_cm_apply_dp_explicit(item netMap)
            results = cons(resultJson results)
        )
    )

    when(getd('axlCNSMapUpdate)
        let((upd)
            upd = errset(axlCNSMapUpdate() nil)
            unless(boomflow_cm_errset_value_ok(upd)
                warnings = cons("axlCNSMapUpdate returned nil or failed." warnings)
            )
        )
    )

    when(refreshDrc
        drcRes = errset(axlDRCUpdate(nil) nil)
        if(drcRes && numberp(car(drcRes)) then
            drcCount = fix(car(drcRes))
            drcOk = t
        else
            drcCount = 0
            drcOk = nil
        )
    )

    dsn = axlDBGetDesign()
    if(dsn then
        drcState = car(errset(dsn->drcState nil))
        drcOutOfDate = if(drcState == t then nil else t)
    else
        drcOutOfDate = t
    )
    modified = boomflow_cm_design_modified()
    ; Determine changed and overall ok from result statuses
    changed = nil
    okOut = t
    foreach(resultJson results
        when(rexMatchp("\"status\":\"applied\"" resultJson) || rexMatchp("\"status\":\"partial\"" resultJson)
            changed = t
        )
        when(rexMatchp("\"status\":\"failed\"" resultJson) || rexMatchp("\"status\":\"partial\"" resultJson) || rexMatchp("\"status\":\"conflict\"" resultJson)
            okOut = nil
        )
    )
    drcJson = boomflow_cm_obj(list(
        boomflow_cm_kv_bool("attempted" if(refreshDrc then t else nil))
        boomflow_cm_kv_bool("ok" drcOk)
        boomflow_cm_kv_num("errorCount" drcCount)
    ))
    return(boomflow_cm_obj(list(
        boomflow_cm_kv_bool("ok" okOut)
        boomflow_cm_kv_str("designName" designName)
        boomflow_cm_kv_str("designPath" designPath)
        boomflow_cm_kv_raw("results" boomflow_cm_arr(reverse(results)))
        boomflow_cm_kv_raw("warnings" boomflow_cm_str_arr(reverse(warnings)))
        boomflow_cm_kv_raw("notes" boomflow_cm_str_arr(notes))
        boomflow_cm_kv_bool("changed" changed)
        boomflow_cm_kv_bool("designModified" modified)
        boomflow_cm_kv_bool("drcOutOfDate" drcOutOfDate)
        boomflow_cm_kv_raw("drcRefresh" drcJson)
    )))
)
)

; -- Snapshot capture -------------------------------------------------------

procedure( boomflow_CM_CaptureSnapshot()
prog((dsn warnings physParts spaceParts elecParts ncParts ccParts dpParts netParts
      routeLayers physNames spaceNames elecNames csetName props nc name domains
      members detail dpPairs dp name netList nets netDbid physCset spacingCset elecCset
      anyProp tableInfo)
    unless(boomflow_cm_has_design()
        return(boomflow_cm_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    warnings = nil
    routeLayers = boomflow_cm_route_layers()
    physNames = boomflow_cm_domain_names('physical)
    spaceNames = boomflow_cm_domain_names('spacing)
    elecNames = boomflow_cm_domain_names('electrical)

    physParts = nil
    foreach(csetName physNames
        unless(upperCase(csetName) == "DEFAULT"
            physParts = cons(boomflow_cm_obj(list(
                boomflow_cm_kv_str("name" csetName)
                boomflow_cm_kv_raw("layers" boomflow_cm_cset_layers_json(csetName 'physical routeLayers))
                boomflow_cm_kv_raw("vias" boomflow_cm_cset_vias_json(csetName))
            )) physParts)
        )
    )
    spaceParts = nil
    foreach(csetName spaceNames
        unless(upperCase(csetName) == "DEFAULT"
            spaceParts = cons(boomflow_cm_obj(list(
                boomflow_cm_kv_str("name" csetName)
                boomflow_cm_kv_raw("layers" boomflow_cm_cset_layers_json(csetName 'spacing routeLayers))
            )) spaceParts)
        )
    )
    elecParts = nil
    foreach(csetName elecNames
        unless(upperCase(csetName) == "DEFAULT"
            let((partsVals entry nm vals)
                partsVals = nil
                vals = boomflow_cm_ecset_values(csetName)
                foreach(entry vals
                    nm = boomflow_cm_constraint_name(car(entry))
                    when(nm != ""
                        partsVals = cons(boomflow_cm_obj(list(
                            boomflow_cm_kv_str("name" nm)
                            boomflow_cm_kv_str("value" nth(1 entry))
                        )) partsVals)
                    )
                )
                elecParts = cons(boomflow_cm_obj(list(
                    boomflow_cm_kv_str("name" csetName)
                    boomflow_cm_kv_raw("values" boomflow_cm_arr(partsVals))
                )) elecParts)
            )
        )
    )

    ncParts = nil
    let((classes)
        classes = car(errset(dsn->netclass nil))
        when(listp(classes)
            foreach(nc classes
                when(nc
                    name = boomflow_cm_as_str(car(errset(nc->name nil)))
                    detail = boomflow_cm_netclass_members(nc)
                    members = nth(0 detail)
                    when(nth(1 detail) > 0
                        warnings = cons(strcat("NetClass '" name "' has " sprintf(nil "%d" fix(nth(1 detail))) " non-net member reference(s) that cannot be restored by rollback.") warnings)
                    )
                    domains = boomflow_cm_netclass_domain_names(nc)
                    ncParts = cons(boomflow_cm_obj(list(
                        boomflow_cm_kv_str("name" name)
                        boomflow_cm_kv_raw("domains" boomflow_cm_str_arr(domains))
                        boomflow_cm_kv_raw("members" boomflow_cm_str_arr(members))
                        boomflow_cm_kv_str("physicalCset" boomflow_cm_prop_str(nc "PHYSICAL_CONSTRAINT_SET"))
                        boomflow_cm_kv_str("spacingCset" boomflow_cm_prop_str(nc "SPACING_CONSTRAINT_SET"))
                        boomflow_cm_kv_str("electricalCset" boomflow_cm_prop_str(nc "ELECTRICAL_CONSTRAINT_SET"))
                    )) ncParts)
                )
            )
        )
    )

    ccParts = nil
    let((ctInfo tables tbl c1 c2 c1Name c2Name cset)
        ctInfo = boomflow_cm_class_tables_json()
        tables = car(errset(axlCnsClassTableFind('classClass) nil))
        when(listp(tables)
            foreach(tbl tables
                when(tbl
                    c1 = car(errset(tbl->netclass1 nil))
                    c2 = car(errset(tbl->netclass2 nil))
                    cset = boomflow_cm_constraint_name(car(errset(tbl->spacing nil)))
                    c1Name = boomflow_cm_table_class_name(c1)
                    c2Name = boomflow_cm_table_class_name(c2)
                    when(c1Name != "" && c2Name != "" && cset != ""
                        ccParts = cons(boomflow_cm_obj(list(
                            boomflow_cm_kv_str("class1" c1Name)
                            boomflow_cm_kv_str("class2" c2Name)
                            boomflow_cm_kv_str("spacingCset" cset)
                        )) ccParts)
                    )
                )
            )
        )
        when(nth(1 ctInfo) > 0
            warnings = cons(strcat("Design has " sprintf(nil "%d" fix(nth(1 ctInfo))) " region-based ClassTable entry(ies); region entries are not captured in snapshots.") warnings)
        )
    )

    dpParts = nil
    dpPairs = car(errset(dsn->diffpair nil))
    when(listp(dpPairs)
        foreach(dp dpPairs
            when(dp
                name = boomflow_cm_as_str(car(errset(dp->name nil)))
                when(name != ""
                    dpParts = cons(boomflow_cm_json_str_raw(name) dpParts)
                )
            )
        )
    )

    netParts = nil
    nets = car(errset(dsn->nets nil))
    when(listp(nets)
        foreach(netDbid nets
            when(netDbid
                name = boomflow_cm_as_str(car(errset(netDbid->name nil)))
                when(name != ""
                    physCset = boomflow_cm_prop_str(netDbid "PHYSICAL_CONSTRAINT_SET")
                    spacingCset = boomflow_cm_prop_str(netDbid "SPACING_CONSTRAINT_SET")
                    elecCset = boomflow_cm_prop_str(netDbid "ELECTRICAL_CONSTRAINT_SET")
                    when(physCset != "" || spacingCset != "" || elecCset != ""
                        netParts = cons(boomflow_cm_obj(list(
                            boomflow_cm_kv_str("name" name)
                            boomflow_cm_kv_str("physicalCset" physCset)
                            boomflow_cm_kv_str("spacingCset" spacingCset)
                            boomflow_cm_kv_str("electricalCset" elecCset)
                        )) netParts)
                    )
                )
            )
        )
    )

    return(boomflow_cm_obj(list(
        boomflow_cm_kv_bool("ok" t)
        boomflow_cm_kv_raw("physicalCsets" boomflow_cm_arr(physParts))
        boomflow_cm_kv_raw("spacingCsets" boomflow_cm_arr(spaceParts))
        boomflow_cm_kv_raw("electricalCsets" boomflow_cm_arr(elecParts))
        boomflow_cm_kv_raw("netClasses" boomflow_cm_arr(ncParts))
        boomflow_cm_kv_raw("classTables" boomflow_cm_arr(ccParts))
        boomflow_cm_kv_raw("diffPairs" boomflow_cm_arr(dpParts))
        boomflow_cm_kv_raw("nets" boomflow_cm_arr(netParts))
        boomflow_cm_kv_raw("warnings" boomflow_cm_str_arr(reverse(warnings)))
    )))
)
)

; -- Rollback ---------------------------------------------------------------

procedure( boomflow_cm_cc_pair_key(c1 c2)
let((a b)
    a = upperCase(boomflow_cm_as_str(c1))
    b = upperCase(boomflow_cm_as_str(c2))
    if(alphalessp(a b) then strcat(a "|" b) else strcat(b "|" a))
)
)

procedure( boomflow_cm_find_current_class_tables()
let((res tables out tbl c1 c2 c1Name c2Name cset)
    out = nil
    res = errset(axlCnsClassTableFind('classClass) nil)
    tables = if(res then car(res) else nil)
    when(listp(tables)
        foreach(tbl tables
            when(tbl
                c1 = car(errset(tbl->netclass1 nil))
                c2 = car(errset(tbl->netclass2 nil))
                c1Name = boomflow_cm_table_class_name(c1)
                c2Name = boomflow_cm_table_class_name(c2)
                cset = boomflow_cm_constraint_name(car(errset(tbl->spacing nil)))
                when(c1Name != "" && c2Name != ""
                    out = cons(list(tbl c1Name c2Name cset) out)
                )
            )
        )
    )
    reverse(out)
)
)

procedure( boomflow_cm_upper_set_list(items)
let((out s)
    out = nil
    when(listp(items)
        foreach(item items
            s = boomflow_cm_upper_trim(boomflow_cm_as_str(item))
            when(s != "" && !member(s out)
                out = cons(s out)
            )
        )
    )
    out
)
)

procedure( boomflow_cm_netclass_referenced(name)
let((tables tbl c1Name c2Name found kind)
    found = nil
    tables = car(errset(axlCnsClassTableFind('classClass) nil))
    when(listp(tables)
        foreach(tbl tables
            when(tbl && !found
                c1Name = boomflow_cm_table_class_name(car(errset(tbl->netclass1 nil)))
                c2Name = boomflow_cm_table_class_name(car(errset(tbl->netclass2 nil)))
                when(upperCase(c1Name) == upperCase(name) || upperCase(c2Name) == upperCase(name)
                    found = t
                )
            )
        )
    )
    foreach(kind list('classRegion 'classClassRegion)
        tables = car(errset(axlCnsClassTableFind(kind) nil))
        when(listp(tables)
            foreach(tbl tables
                when(tbl && !found
                    c1Name = boomflow_cm_table_class_name(car(errset(tbl->netclass1 nil)))
                    c2Name = boomflow_cm_table_class_name(car(errset(tbl->netclass2 nil)))
                    when(upperCase(c1Name) == upperCase(name) || upperCase(c2Name) == upperCase(name)
                        found = t
                    )
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_cset_referenced(domainSym name)
let((dsn classes nc netDbid nets propName target found tables tbl dpList dp kind)
    found = nil
    target = upperCase(boomflow_cm_trim(boomflow_cm_as_str(name)))
    propName = cond(
        (domainSym == 'physical "PHYSICAL_CONSTRAINT_SET")
        (domainSym == 'spacing "SPACING_CONSTRAINT_SET")
        (domainSym == 'electrical "ELECTRICAL_CONSTRAINT_SET")
        (t "")
    )
    when(target != ""
        dsn = axlDBGetDesign()
        classes = car(errset(dsn->netclass nil))
        when(listp(classes)
            foreach(nc classes
                when(nc && !found && propName != ""
                    when(upperCase(boomflow_cm_prop_str(nc propName)) == target found = t)
                )
            )
        )
        nets = car(errset(dsn->nets nil))
        when(listp(nets)
            foreach(netDbid nets
                when(netDbid && !found && propName != ""
                    when(upperCase(boomflow_cm_prop_str(netDbid propName)) == target found = t)
                )
            )
        )
        dpList = car(errset(dsn->diffpair nil))
        when(listp(dpList)
            foreach(dp dpList
                when(dp && !found && propName != ""
                    when(upperCase(boomflow_cm_prop_str(dp propName)) == target found = t)
                )
            )
        )
        when(domainSym == 'spacing && !found
            foreach(kind list('classClass 'classRegion 'classClassRegion)
                tables = car(errset(axlCnsClassTableFind(kind) nil))
                when(listp(tables)
                    foreach(tbl tables
                        when(tbl && !found
                            when(upperCase(boomflow_cm_constraint_name(car(errset(tbl->spacing nil)))) == target found = t)
                        )
                    )
                )
            )
        )
    )
    found
)
)

procedure( boomflow_cm_normalize_value_pairs(vals skipVias)
let((out pair nm val)
    out = nil
    when(listp(vals)
        foreach(pair vals
            when(listp(pair) && length(pair) >= 2
                nm = boomflow_cm_trim(boomflow_cm_constraint_name(car(pair)))
                val = if(stringp(nth(1 pair)) then nth(1 pair) else boomflow_cm_val_to_str(nth(1 pair)))
                when(nm != "" && !(skipVias && lowerCase(nm) == "vias")
                    out = cons(list(upperCase(nm) val) out)
            )
        )
    )
    reverse(out)
)
)
)

procedure( boomflow_cm_value_pairs_equal(a b)
let((ok)
    if(length(a) != length(b) then
        nil
    else
        ok = t
        foreach(pair a
            when(ok
                let((found)
                    found = boomflow_cm_entry_value(b car(pair))
                    unless(found != nil && boomflow_cm_values_equal(found nth(1 pair))
                        ok = nil)
                )
            )
        )
        ok
    )
)
)

procedure( boomflow_cm_filtered_layer_rows(layers skipVias)
let((rows row layerName vals)
    rows = nil
    when(listp(layers)
        foreach(row layers
            when(listp(row) && length(row) >= 2
                let((layerName)
                    layerName = boomflow_cm_trim(boomflow_cm_as_str(nth(0 row)))
                    vals = boomflow_cm_normalize_value_pairs(nth(1 row) skipVias)
                    when(layerName != "" && vals
                        rows = cons(list(upperCase(layerName) vals) rows)
                    )
                )
            )
        )
    )
    reverse(rows)
)
)

procedure( boomflow_cm_layers_match(snapLayers currentLayers)
let((rowsA rowsB ok)
    rowsA = boomflow_cm_filtered_layer_rows(snapLayers t)
    rowsB = boomflow_cm_filtered_layer_rows(currentLayers t)
    if(length(rowsA) != length(rowsB) then
        nil
    else
        ok = t
        foreach(row rowsA
            when(ok
                let((found)
                    found = nil
                    foreach(cRow rowsB
                        when(!found && car(cRow) == car(row) found = cRow)
                    )
                    unless(found && boomflow_cm_value_pairs_equal(nth(1 row) nth(1 found))
                        ok = nil)
                )
            )
        )
        ok
    )
)
)

procedure( boomflow_cm_current_vias_match(name snapVias)
let((res vias ua ub ok)
    if(getd('axlCnsGetViaList) then
        res = errset(axlCnsGetViaList(name) nil)
        vias = if(res then car(res) else nil)
        ua = boomflow_cm_name_list_upper(vias)
        ub = boomflow_cm_name_list_upper(snapVias)
        if(length(ua) != length(ub) then
            nil
        else
            ok = t
            foreach(v ua
                when(ok && !member(v ub) ok = nil)
            )
            ok
        )
    else
        if(listp(snapVias) && snapVias then nil else t)
    )
)
)

procedure( boomflow_cm_locked_cset_matches(domainSym name item routeLayers)
let((snapLayers snapVias curLayers curRows layerOk viaOk)
    snapLayers = nth(1 item)
    snapVias = nth(2 item)
    curRows = nil
    routeLayers = if(listp(routeLayers) && routeLayers then routeLayers else boomflow_cm_route_layers())
    foreach(layer routeLayers
        curRows = cons(list(layer boomflow_cm_cns_entries(name layer domainSym nil)) curRows)
    )
    curRows = reverse(curRows)
    layerOk = boomflow_cm_layers_match(snapLayers curRows)
    viaOk = if(domainSym == 'physical then boomflow_cm_current_vias_match(name snapVias) else t)
    if(layerOk && viaOk then t else nil)
)
)

procedure( boomflow_cm_elec_snapshot_matches(name item)
let((snapPairs curPairs)
    snapPairs = boomflow_cm_normalize_value_pairs(nth(1 item) nil)
    curPairs = boomflow_cm_normalize_value_pairs(boomflow_cm_ecset_values(name) nil)
    boomflow_cm_value_pairs_equal(snapPairs curPairs)
)
)

procedure( boomflow_cm_rollback_cset_layers(snapLayers routeLayers)
let((out effectiveLayers layer layerName row found)
    snapLayers = if(listp(snapLayers) then snapLayers else nil)
    effectiveLayers = if(listp(routeLayers) && routeLayers then routeLayers else nil)
    if(!effectiveLayers then
        snapLayers
    else
        out = nil
        foreach(layer effectiveLayers
            layerName = boomflow_cm_trim(boomflow_cm_as_str(layer))
            found = nil
            foreach(row snapLayers
                when(!found && listp(row) && upperCase(boomflow_cm_trim(boomflow_cm_as_str(nth(0 row)))) == upperCase(layerName)
                    found = t
                    out = cons(row out)
                )
            )
            unless(found
                out = cons(list(layerName nil) out)
            )
        )
        reverse(out)
    )
)
)

procedure( boomflow_CM_Rollback(physSnap spacingSnap elecSnap ncSnap ccSnap dpNames netSnap createdPhys createdSpace createdElec createdNc createdCc createdDp refreshDrc)
prog((dsn designName designPath readOnly routeLayers netMap results resultJson
      warnings notes changed mapCleared drcRes drcCount drcOk drcState drcOutOfDate modified drcJson
      snapshotNames snapshotNc snapshotCc snapshotNet snapshotPhys snapshotSpace snapshotElec snapshotDp
      currentTables snapCcKeys entry key c1 c2 cset existing tbl res ret
      classes nc name domains members props physCset spacingCset elecCset created
      netMapNames pair ncName found classResult warningsLocal errorsLocal
      netPropsChanged addedList removedList fieldsLocal
      currentDpNames dp setMap okOut
      createdPhysSet createdSpaceSet createdElecSet createdNcSet createdCcSet createdDpSet
      nc1Obj nc2Obj foundTbl readback beforeVal updRes updTbl stillExists referenced)
    unless(boomflow_cm_has_design()
        return(boomflow_cm_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    readOnly = if(car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
    when(readOnly
        return(boomflow_cm_json_err("The current design is read-only."))
    )
    designName = boomflow_cm_current_design_name()
    designPath = boomflow_cm_drawing_path()
    routeLayers = boomflow_cm_route_layers()
    netMap = boomflow_cm_net_map()
    results = nil
    warnings = nil
    notes = nil
    changed = nil

    ; Snapshot lookup sets
    snapshotPhys = nil
    foreach(item physSnap when(listp(item) snapshotPhys = cons(boomflow_cm_upper_trim(nth(0 item)) snapshotPhys)))
    snapshotSpace = nil
    foreach(item spacingSnap when(listp(item) snapshotSpace = cons(boomflow_cm_upper_trim(nth(0 item)) snapshotSpace)))
    snapshotElec = nil
    foreach(item elecSnap when(listp(item) snapshotElec = cons(boomflow_cm_upper_trim(nth(0 item)) snapshotElec)))
    snapshotNc = nil
    foreach(item ncSnap when(listp(item) snapshotNc = cons(boomflow_cm_upper_trim(nth(0 item)) snapshotNc)))
    snapshotCc = nil
    foreach(item ccSnap
        when(listp(item)
            snapshotCc = cons(strcat(boomflow_cm_cc_pair_key(nth(0 item) nth(1 item)) "|" boomflow_cm_upper_trim(nth(2 item))) snapshotCc)
        )
    )
    snapshotNet = nil
    foreach(item netSnap
        when(listp(item)
            snapshotNet = cons(cons(boomflow_cm_upper_trim(nth(0 item)) item) snapshotNet)
        )
    )
    snapshotDp = nil
    when(listp(dpNames)
        foreach(dn dpNames
            snapshotDp = cons(boomflow_cm_upper_trim(boomflow_cm_as_str(dn)) snapshotDp)
        )
    )

    ; Objects created by the last apply: rollback only deletes names in these sets
    createdPhysSet = boomflow_cm_upper_set_list(createdPhys)
    createdSpaceSet = boomflow_cm_upper_set_list(createdSpace)
    createdElecSet = boomflow_cm_upper_set_list(createdElec)
    createdNcSet = boomflow_cm_upper_set_list(createdNc)
    createdCcSet = boomflow_cm_upper_set_list(createdCc)
    createdDpSet = boomflow_cm_upper_set_list(createdDp)

    when(getd('axlCNSMapClear) && getd('axlCNSMapUpdate)
        mapCleared = errset(axlCNSMapClear() nil)
        unless(boomflow_cm_errset_value_ok(mapCleared)
            warnings = cons("axlCNSMapClear returned nil or failed." warnings)
        )
    )

    ; A. Delete only Class-Class entries recorded as created by the last apply and absent from snapshot
    currentTables = boomflow_cm_find_current_class_tables()
    foreach(entry currentTables
        let((tbl c1Name c2Name cset pairKey key)
            tbl = nth(0 entry)
            c1Name = nth(1 entry)
            c2Name = nth(2 entry)
            cset = nth(3 entry)
            pairKey = boomflow_cm_cc_pair_key(c1Name c2Name)
            key = strcat(pairKey "|" boomflow_cm_upper_trim(cset))
            when(member(key createdCcSet)
                unless(member(key snapshotCc)
                    let((delRes)
                        delRes = errset(axlCnsClassTableDelete(tbl) nil)
                        if(delRes && car(delRes) then
                            stillExists = nil
                            let((remaining r)
                                remaining = boomflow_cm_find_current_class_tables()
                                foreach(r remaining
                                    when(boomflow_cm_cc_pair_key(nth(1 r) nth(2 r)) == pairKey && boomflow_cm_upper_trim(nth(3 r)) == boomflow_cm_upper_trim(cset)
                                        stillExists = t
                                    )
                                )
                            )
                            if(stillExists then
                                warnings = cons(strcat("Class-Class " c1Name "-" c2Name " created by the last apply is still present after delete.") warnings)
                            else
                                changed = t
                                results = cons(boomflow_cm_result_json("class_class" strcat(c1Name "-" c2Name) "applied" "delete" nil ""
                                    nil nil nil nil nil nil nil nil 0 0) results)
                            )
                        else
                            results = cons(boomflow_cm_result_json("class_class" strcat(c1Name "-" c2Name) "failed" "delete" nil
                                "Failed to delete a Class-Class entry created by the last apply."
                                nil nil nil nil nil nil nil nil 0 0) results)
                        )
                    )
                )
            )
        )
    )

    ; B. Delete only unreferenced NetClasses recorded as created by the last apply and absent from snapshot
    let((classes2)
        classes2 = car(errset(dsn->netclass nil))
        when(listp(classes2)
            foreach(nc classes2
                when(nc
                    ncName = boomflow_cm_as_str(car(errset(nc->name nil)))
                    when(member(upperCase(ncName) createdNcSet)
                        unless(member(upperCase(ncName) snapshotNc)
                            if(boomflow_cm_netclass_referenced(ncName) then
                                warnings = cons(strcat("Skipped deleting NetClass '" ncName "' created by the last apply because it is still referenced.") warnings)
                            else
                                let((delRes)
                                    delRes = errset(axlNetClassDelete(nc) nil)
                                    if(delRes && car(delRes) then
                                        if(boomflow_cm_find_netclass(ncName) then
                                            warnings = cons(strcat("NetClass '" ncName "' created by the last apply is still present after delete.") warnings)
                                        else
                                            changed = t
                                            results = cons(boomflow_cm_result_json("netclass" ncName "applied" "delete" nil ""
                                                nil nil nil nil nil nil nil nil 0 0) results)
                                        )
                                    else
                                        warnings = cons(strcat("Failed to delete NetClass '" ncName "' created by the last apply.") warnings)
                                    )
                                )
                            )
                        )
                    )
                )
            )
        )
    )

    ; C. Restore snapshot CSets (including empty snapshots) over full route layer coverage
    when(listp(physSnap)
        foreach(item physSnap
            when(listp(item)
                let((name fullLayers manualItem)
                    name = boomflow_cm_upper_trim(boomflow_cm_as_str(nth(0 item)))
                    if(boomflow_cm_domain_locked('physical) || boomflow_cm_cset_locked('physical name) then
                        if(boomflow_cm_locked_cset_matches('physical name item routeLayers) then
                            notes = cons(strcat("Physical CSet '" name "' is locked and already matches the snapshot; left unchanged.") notes)
                        else
                            results = cons(boomflow_cm_result_json("physical_cset" name "failed" "restore" nil
                                strcat("Physical constraint domain or CSet '" name "' is locked and its current values differ from the snapshot.") nil nil nil nil nil nil nil nil 0 0) results)
                        )
                    else
                        fullLayers = boomflow_cm_rollback_cset_layers(nth(1 item) routeLayers)
                        manualItem = list(nth(0 item) fullLayers nth(2 item))
                        resultJson = boomflow_cm_apply_cset(manualItem 'physical "physical_cset" routeLayers)
                        results = cons(resultJson results)
                    )
                )
            )
        )
    )
    when(listp(spacingSnap)
        foreach(item spacingSnap
            when(listp(item)
                let((name fullLayers manualItem)
                    name = boomflow_cm_upper_trim(boomflow_cm_as_str(nth(0 item)))
                    if(boomflow_cm_domain_locked('spacing) || boomflow_cm_cset_locked('spacing name) then
                        if(boomflow_cm_locked_cset_matches('spacing name item routeLayers) then
                            notes = cons(strcat("Spacing CSet '" name "' is locked and already matches the snapshot; left unchanged.") notes)
                        else
                            results = cons(boomflow_cm_result_json("spacing_cset" name "failed" "restore" nil
                                strcat("Spacing constraint domain or CSet '" name "' is locked and its current values differ from the snapshot.") nil nil nil nil nil nil nil nil 0 0) results)
                        )
                    else
                        fullLayers = boomflow_cm_rollback_cset_layers(nth(1 item) routeLayers)
                        manualItem = list(nth(0 item) fullLayers)
                        resultJson = boomflow_cm_apply_cset(manualItem 'spacing "spacing_cset" routeLayers)
                        results = cons(resultJson results)
                    )
                )
            )
        )
    )
    when(listp(elecSnap)
        foreach(item elecSnap
            when(listp(item)
                let((name)
                    name = boomflow_cm_upper_trim(boomflow_cm_as_str(nth(0 item)))
                    if(boomflow_cm_domain_locked('electrical) || boomflow_cm_cset_locked('electrical name) then
                        if(boomflow_cm_elec_snapshot_matches(name item) then
                            notes = cons(strcat("Electrical CSet '" name "' is locked and already matches the snapshot; left unchanged.") notes)
                        else
                            results = cons(boomflow_cm_result_json("electrical_cset" name "failed" "restore" nil
                                strcat("Electrical constraint domain or CSet '" name "' is locked and its current values differ from the snapshot.") nil nil nil nil nil nil nil nil 0 0) results)
                        )
                    else
                        resultJson = boomflow_cm_apply_electrical(item)
                        results = cons(resultJson results)
                    )
                )
            )
        )
    )

    ; D. Restore / create snapshot NetClasses, properties and direct members
    when(listp(ncSnap)
        foreach(item ncSnap
            when(listp(item)
                name = boomflow_cm_upper_trim(nth(0 item))
                domains = nth(1 item)
                physCset = boomflow_cm_upper_trim(nth(2 item))
                spacingCset = boomflow_cm_upper_trim(nth(3 item))
                elecCset = boomflow_cm_upper_trim(nth(4 item))
                members = nth(5 item)
                warningsLocal = nil
                errorsLocal = nil
                fieldsLocal = nil
                addedList = nil
                removedList = nil
                nc = boomflow_cm_find_netclass(name)
                created = nil
                if(nc then
                    let((existingDomains)
                        existingDomains = boomflow_cm_netclass_domain_names(nc)
                        unless(equal(sortDomainList(existingDomains) sortDomainList(domains))
                            warningsLocal = cons(strcat("NetClass '" name "' domains differ from snapshot; domains cannot be changed in 17.4.") warningsLocal)
                        )
                    )
                else
                    let((symbols resCreate vCreate)
                        symbols = nil
                        when(listp(domains)
                            foreach(d domains symbols = cons(stringToSymbol(lowerCase(boomflow_cm_as_str(d))) symbols))
                        )
                        resCreate = errset(axlNetClassCreate(name symbols) nil)
                        vCreate = if(resCreate then car(resCreate) else nil)
                        if(vCreate then
                            nc = vCreate
                            created = t
                            changed = t
                        else
                            errorsLocal = cons(strcat("Failed to recreate NetClass '" name "' from snapshot.") errorsLocal)
                        )
                    )
                )
                when(nc
                    ; props restore
                    foreach(pair list(
                        list("PHYSICAL_CONSTRAINT_SET" physCset)
                        list("SPACING_CONSTRAINT_SET" spacingCset)
                        list("ELECTRICAL_CONSTRAINT_SET" elecCset)
                    )
                        let((propName propVal beforeVal)
                            propName = nth(0 pair)
                            propVal = nth(1 pair)
                            beforeVal = boomflow_cm_prop_str(nc propName)
                            if(propVal == "" then
                                when(beforeVal != ""
                                    if(boomflow_cm_delete_prop(nc propName) then
                                        changed = t
                                        fieldsLocal = cons(boomflow_cm_change_obj(propName beforeVal "") fieldsLocal)
                                    else
                                        warningsLocal = cons(strcat("Could not clear " propName " on NetClass " name ".") warningsLocal)
                                    )
                                )
                            else
                                unless(boomflow_cm_values_equal(beforeVal propVal)
                                    if(boomflow_cm_set_prop(nc propName propVal) then
                                        changed = t
                                        fieldsLocal = cons(boomflow_cm_change_obj(propName beforeVal propVal) fieldsLocal)
                                    else
                                        warningsLocal = cons(strcat("Could not restore " propName "=" propVal " on NetClass " name ".") warningsLocal)
                                    )
                                )
                            )
                        )
                    )
                    ; direct member restore
                    let((membersCur memberObj mName mType targetUpper targetObj curUpper)
                        targetUpper = nil
                        when(listp(members)
                            foreach(m members
                                let((ms) ms = boomflow_cm_trim(boomflow_cm_as_str(m))
                                    when(ms != "" && !member(upperCase(ms) targetUpper) targetUpper = cons(upperCase(ms) targetUpper))
                                )
                            )
                        )
                        curUpper = nil
                        membersCur = car(errset(nc->groupMembers nil))
                        when(listp(membersCur)
                            foreach(memberObj membersCur
                                mName = boomflow_cm_as_str(car(errset(memberObj->name nil)))
                                mType = upperCase(boomflow_cm_as_str(car(errset(memberObj->objType nil))))
                                when(mName != "" && (mType == "NET" || mType == "")
                                    curUpper = cons(upperCase(mName) curUpper)
                                    unless(member(upperCase(mName) targetUpper)
                                        let((rmRes)
                                            rmRes = errset(axlNetClassRemove(nc memberObj) nil)
                                            if(rmRes && car(rmRes) then
                                                removedList = cons(mName removedList)
                                                changed = t
                                            else
                                                warningsLocal = cons(strcat("Could not remove net '" mName "' from NetClass " name " during rollback.") warningsLocal)
                                            )
                                        )
                                    )
                                )
                            )
                        )
                        when(listp(members)
                            foreach(m members
                                let((ms netDbid needAdd oldClasses dSym oldCls)
                                    ms = boomflow_cm_trim(boomflow_cm_as_str(m))
                                    when(ms != ""
                                        unless(member(upperCase(ms) curUpper)
                                            netDbid = boomflow_cm_find_net(ms netMap)
                                            if(!netDbid then
                                                warningsLocal = cons(strcat("Snapshot net '" ms "' no longer exists; cannot restore membership in '" name "'.") warningsLocal)
                                            else
                                                oldClasses = nil
                                                when(listp(domains)
                                                    foreach(d domains
                                                        dSym = stringToSymbol(lowerCase(boomflow_cm_as_str(d)))
                                                        oldCls = car(errset(axlNetClassGet(netDbid dSym nil) nil))
                                                        when(oldCls && oldCls != nc
                                                            unless(member(oldCls oldClasses) oldClasses = cons(oldCls oldClasses))
                                                        )
                                                    )
                                                )
                                                foreach(oldCls oldClasses
                                                    errset(axlNetClassRemove(oldCls netDbid) nil)
                                                )
                                                let((addRes)
                                                    addRes = errset(axlNetClassAdd(nc netDbid) nil)
                                                    if(addRes && car(addRes) then
                                                        addedList = cons(ms addedList)
                                                        changed = t
                                                    else
                                                        warningsLocal = cons(strcat("Could not restore net '" ms "' to NetClass " name ".") warningsLocal)
                                                    )
                                                )
                                            )
                                        )
                                    )
                                )
                            )
                        )
                    )
                )
                let((st)
                    st = if(errorsLocal then "failed" else if(warningsLocal then "partial" else "applied"))
                    results = cons(boomflow_cm_result_json("netclass" name st if(created then "create" else "update") created
                        buildString(reverse(errorsLocal) ";")
                        reverse(warningsLocal) nil reverse(fieldsLocal) nil nil reverse(addedList) nil reverse(removedList) 0 0) results)
                )
            )
        )
    )

    ; E. Restore snapshot ClassClass entries
    when(listp(ccSnap)
        foreach(item ccSnap
            when(listp(item)
                c1 = boomflow_cm_upper_trim(nth(0 item))
                c2 = boomflow_cm_upper_trim(nth(1 item))
                cset = boomflow_cm_upper_trim(nth(2 item))
                warningsLocal = nil
                errorsLocal = nil
                fieldsLocal = nil
                nc1Obj = boomflow_cm_find_netclass(c1)
                nc2Obj = boomflow_cm_find_netclass(c2)
                if(!nc1Obj || !nc2Obj then
                    warningsLocal = cons(strcat("Cannot restore Class-Class " c1 "-" c2 ": referenced NetClass is missing.") warningsLocal)
                else if(!boomflow_cm_cset_exists('spacing cset) then
                    warningsLocal = cons(strcat("Cannot restore Class-Class " c1 "-" c2 ": spacing CSet '" cset "' is missing.") warningsLocal)
                else
                    existing = car(errset(axlCnsClassTableSeek(nc1Obj nc2Obj nil) nil))
                    if(existing then
                        beforeVal = boomflow_cm_constraint_name(car(errset(existing->spacing nil)))
                        if(boomflow_cm_values_equal(beforeVal cset) then
                            fieldsLocal = nil
                        else
                            updRes = errset(axlCnsClassTableCreate(nc1Obj nc2Obj nil 'spacing cset) nil)
                            updTbl = if(updRes then car(updRes) else nil)
                            unless(updTbl
                                warningsLocal = cons(strcat("Failed to update Class-Class " c1 "-" c2 " during rollback.") warningsLocal)
                            )
                            readback = ""
                            when(updTbl
                                readback = boomflow_cm_constraint_name(car(errset(updTbl->spacing nil)))
                            )
                            when(readback == ""
                                foundTbl = car(errset(axlCnsClassTableSeek(nc1Obj nc2Obj nil) nil))
                                when(foundTbl readback = boomflow_cm_constraint_name(car(errset(foundTbl->spacing nil))))
                            )
                            unless(boomflow_cm_values_equal(readback cset)
                                warningsLocal = cons(strcat("Spacing CSet readback mismatch for Class-Class " c1 "-" c2 " after rollback.") warningsLocal)
                            )
                            when(updTbl && boomflow_cm_values_equal(readback cset)
                                changed = t
                                fieldsLocal = cons(boomflow_cm_change_obj("spacing" beforeVal cset) fieldsLocal)
                            )
                        )
                    else
                        let((createRes createTbl)
                            createRes = errset(axlCnsClassTableCreate(nc1Obj nc2Obj nil 'spacing cset) nil)
                            createTbl = if(createRes then car(createRes) else nil)
                            if(createTbl then
                                readback = boomflow_cm_constraint_name(car(errset(createTbl->spacing nil)))
                                when(readback == ""
                                    foundTbl = car(errset(axlCnsClassTableSeek(nc1Obj nc2Obj nil) nil))
                                    when(foundTbl readback = boomflow_cm_constraint_name(car(errset(foundTbl->spacing nil))))
                                )
                                unless(boomflow_cm_values_equal(readback cset)
                                    warningsLocal = cons(strcat("Spacing CSet readback mismatch for recreated Class-Class " c1 "-" c2 " during rollback.") warningsLocal)
                                )
                                changed = t
                                fieldsLocal = cons(boomflow_cm_change_obj("spacing" "" cset) fieldsLocal)
                            else
                                errorsLocal = cons(strcat("Failed to recreate Class-Class " c1 "-" c2 " during rollback.") errorsLocal)
                            )
                        )
                    )
                )
                )
                let((st)
                    st = if(errorsLocal then "failed" else if(warningsLocal then "partial" else "applied"))
                    when(errorsLocal == nil && warningsLocal == nil && fieldsLocal == nil
                        notes = cons(strcat("Class-Class " c1 "-" c2 " already matches snapshot.") notes)
                    )
                    results = cons(boomflow_cm_result_json("class_class" strcat(c1 "-" c2) st "restore" nil
                        buildString(reverse(errorsLocal) ";")
                        reverse(warningsLocal) nil reverse(fieldsLocal) nil nil nil nil nil 0 0) results)
                )
            )
        )
    )

    ; F. Restore net-level managed properties across all nets
    let((nets2 netDbid nm xorP xorS xorE snapPair snapItem snapP snapS snapE anyChanged fieldsNet errorsLocal warningsLocal)
        anyChanged = nil
        fieldsNet = nil
        errorsLocal = nil
        warningsLocal = nil
        nets2 = car(errset(dsn->nets nil))
        when(listp(nets2)
            foreach(netDbid nets2
                when(netDbid
                    nm = boomflow_cm_as_str(car(errset(netDbid->name nil)))
                    when(nm != ""
                        snapPair = boomflow_cm_alist_get(upperCase(nm) snapshotNet)
                        snapItem = if(snapPair then cdr(snapPair) else nil)
                        snapP = if(snapItem then boomflow_cm_as_str(nth(1 snapItem)) else "")
                        snapS = if(snapItem then boomflow_cm_as_str(nth(2 snapItem)) else "")
                        snapE = if(snapItem then boomflow_cm_as_str(nth(3 snapItem)) else "")
                        foreach(propPair list(
                            list("PHYSICAL_CONSTRAINT_SET" snapP)
                            list("SPACING_CONSTRAINT_SET" snapS)
                            list("ELECTRICAL_CONSTRAINT_SET" snapE)
                        )
                            let((pName pTarget curVal)
                                pName = nth(0 propPair)
                                pTarget = nth(1 propPair)
                                curVal = boomflow_cm_prop_str(netDbid pName)
                                unless(boomflow_cm_values_equal(curVal pTarget)
                                    if(pTarget == "" then
                                        if(boomflow_cm_delete_prop(netDbid pName) then
                                            anyChanged = t
                                            fieldsNet = cons(boomflow_cm_change_obj(strcat(nm "/" pName) curVal "") fieldsNet)
                                        else
                                            errorsLocal = cons(strcat("Could not clear " pName " on net " nm " (current '" curVal "').") errorsLocal)
                                        )
                                    else
                                        if(boomflow_cm_set_prop(netDbid pName pTarget) then
                                            anyChanged = t
                                            fieldsNet = cons(boomflow_cm_change_obj(strcat(nm "/" pName) curVal pTarget) fieldsNet)
                                        else
                                            errorsLocal = cons(strcat("Could not restore " pName "=" pTarget " on net " nm " (current '" curVal "').") errorsLocal)
                                        )
                                    )
                                )
                            )
                        )
                    )
                )
            )
        )
        when(anyChanged || errorsLocal
            when(anyChanged changed = t)
            let((st errText)
                st = if(errorsLocal then "failed" else if(warningsLocal then "partial" else "applied"))
                errText = if(errorsLocal then buildString(reverse(errorsLocal) ";") else "")
                results = cons(boomflow_cm_result_json("net_props" "NET PROPERTIES" st "restore" nil errText
                    reverse(warningsLocal) nil reverse(fieldsNet) nil nil nil nil nil 0 0) results)
            )
        )
    )

    ; G. Delete only unreferenced CSets recorded as created by the last apply and absent from snapshot (DEFAULT is never touched)
    let((namesToDelete)
        namesToDelete = boomflow_cm_domain_names('physical)
        foreach(nm namesToDelete
            when(member(upperCase(nm) createdPhysSet)
                unless(upperCase(nm) == "DEFAULT" || member(upperCase(nm) snapshotPhys)
                    if(boomflow_cm_cset_referenced('physical nm) then
                        warnings = cons(strcat("Skipped deleting physical CSet '" nm "' created by the last apply because it is still referenced.") warnings)
                    else
                        let((delRes)
                            delRes = errset(axlCNSDelete('physical nm) nil)
                            if(delRes && car(delRes) then
                                if(boomflow_cm_cset_exists('physical nm) then
                                    warnings = cons(strcat("Physical CSet '" nm "' created by the last apply is still present after delete.") warnings)
                                else
                                    changed = t
                                    results = cons(boomflow_cm_result_json("physical_cset" nm "applied" "delete" nil "" nil nil nil nil nil nil nil nil 0 0) results)
                                )
                            else
                                warnings = cons(strcat("Could not delete physical CSet '" nm "' created by the last apply (it may still be referenced).") warnings)
                            )
                        )
                    )
                )
            )
        )
        namesToDelete = boomflow_cm_domain_names('spacing)
        foreach(nm namesToDelete
            when(member(upperCase(nm) createdSpaceSet)
                unless(upperCase(nm) == "DEFAULT" || member(upperCase(nm) snapshotSpace)
                    if(boomflow_cm_cset_referenced('spacing nm) then
                        warnings = cons(strcat("Skipped deleting spacing CSet '" nm "' created by the last apply because it is still referenced.") warnings)
                    else
                        let((delRes)
                            delRes = errset(axlCNSDelete('spacing nm) nil)
                            if(delRes && car(delRes) then
                                if(boomflow_cm_cset_exists('spacing nm) then
                                    warnings = cons(strcat("Spacing CSet '" nm "' created by the last apply is still present after delete.") warnings)
                                else
                                    changed = t
                                    results = cons(boomflow_cm_result_json("spacing_cset" nm "applied" "delete" nil "" nil nil nil nil nil nil nil nil 0 0) results)
                                )
                            else
                                warnings = cons(strcat("Could not delete spacing CSet '" nm "' created by the last apply (it may still be referenced).") warnings)
                            )
                        )
                    )
                )
            )
        )
        namesToDelete = boomflow_cm_domain_names('electrical)
        foreach(nm namesToDelete
            when(member(upperCase(nm) createdElecSet)
                unless(upperCase(nm) == "DEFAULT" || member(upperCase(nm) snapshotElec)
                    if(boomflow_cm_cset_referenced('electrical nm) then
                        warnings = cons(strcat("Skipped deleting electrical CSet '" nm "' created by the last apply because it is still referenced.") warnings)
                    else
                        let((delRes)
                            delRes = errset(axlCNSEcsetDelete(nm) nil)
                            if(delRes && car(delRes) then
                                if(boomflow_cm_cset_exists('electrical nm) then
                                    warnings = cons(strcat("Electrical CSet '" nm "' created by the last apply is still present after delete.") warnings)
                                else
                                    changed = t
                                    results = cons(boomflow_cm_result_json("electrical_cset" nm "applied" "delete" nil "" nil nil nil nil nil nil nil nil 0 0) results)
                                )
                            else
                                warnings = cons(strcat("Could not delete electrical CSet '" nm "' created by the last apply (it may still be referenced).") warnings)
                            )
                        )
                    )
                )
            )
        )
    )

    ; H. Differential pairs: delete only pairs recorded as created by the last apply; membership restore is best-effort
    let((dpList dp nm createdPairs missingSnap)
        dpList = car(errset(dsn->diffpair nil))
        when(listp(dpList)
            foreach(dp dpList
                when(dp
                    nm = boomflow_cm_as_str(car(errset(dp->name nil)))
                    when(nm != "" && member(upperCase(nm) createdDpSet) && !member(upperCase(nm) snapshotDp)
                        let((delRes)
                            delRes = errset(axlDiffPair(dp) nil)
                            if(delRes && car(delRes) then
                                if(car(errset(axlDiffPairDBID(nm) nil)) then
                                    warnings = cons(strcat("Differential pair '" nm "' created by the last apply is still present after delete.") warnings)
                                else
                                    changed = t
                                    results = cons(boomflow_cm_result_json("diff_pair" nm "applied" "delete" nil "" nil nil nil nil nil nil nil nil 0 0) results)
                                )
                            else
                                warnings = cons(strcat("Could not delete differential pair '" nm "' created by the last apply.") warnings)
                            )
                        )
                    )
                )
            )
        )
        foreach(dn snapshotDp
            unless(car(errset(axlDiffPairDBID(dn) nil))
                warnings = cons(strcat("Differential pair '" dn "' from the snapshot no longer exists; auto/explicit pair membership cannot be recreated without net pair data.") warnings)
            )
        )
        when(snapshotDp
            notes = cons("Differential pair rollback is best-effort: pairs created by the last apply are deleted; existing pair membership is kept as-is because snapshots do not store positive/negative net pairs." notes)
        )
    )

    when(getd('axlCNSMapUpdate)
        let((upd)
            upd = errset(axlCNSMapUpdate() nil)
            unless(boomflow_cm_errset_value_ok(upd)
                warnings = cons("axlCNSMapUpdate returned nil or failed." warnings)
            )
        )
    )
    when(refreshDrc
        drcRes = errset(axlDRCUpdate(nil) nil)
        if(drcRes && numberp(car(drcRes)) then
            drcCount = fix(car(drcRes))
            drcOk = t
        else
            drcCount = 0
            drcOk = nil
        )
    )
    dsn = axlDBGetDesign()
    if(dsn then
        drcState = car(errset(dsn->drcState nil))
        drcOutOfDate = if(drcState == t then nil else t)
    else
        drcOutOfDate = t
    )
    modified = boomflow_cm_design_modified()
    changed = nil
    okOut = t
    foreach(resultJson results
        when(rexMatchp("\"status\":\"applied\"" resultJson) || rexMatchp("\"status\":\"partial\"" resultJson)
            changed = t
        )
        when(rexMatchp("\"status\":\"failed\"" resultJson) || rexMatchp("\"status\":\"partial\"" resultJson) || rexMatchp("\"status\":\"conflict\"" resultJson) || rexMatchp("\"status\":\"skipped\"" resultJson)
            okOut = nil
        )
    )
    drcJson = boomflow_cm_obj(list(
        boomflow_cm_kv_bool("attempted" if(refreshDrc then t else nil))
        boomflow_cm_kv_bool("ok" drcOk)
        boomflow_cm_kv_num("errorCount" drcCount)
    ))
    return(boomflow_cm_obj(list(
        boomflow_cm_kv_bool("ok" okOut)
        boomflow_cm_kv_str("designName" designName)
        boomflow_cm_kv_str("designPath" designPath)
        boomflow_cm_kv_raw("results" boomflow_cm_arr(reverse(results)))
        boomflow_cm_kv_raw("warnings" boomflow_cm_str_arr(reverse(warnings)))
        boomflow_cm_kv_raw("notes" boomflow_cm_str_arr(reverse(notes)))
        boomflow_cm_kv_bool("changed" changed)
        boomflow_cm_kv_bool("designModified" modified)
        boomflow_cm_kv_bool("drcOutOfDate" drcOutOfDate)
        boomflow_cm_kv_raw("drcRefresh" drcJson)
    )))
)
)
