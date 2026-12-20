; BoomFlow XCross stackup template tool (Allegro 17.4 + High Speed).
; Reads the active single-stackup cross section, applies stackup layer fields
; with material-first writes and readback comparison, and lands impedance rows
; per BoomFlow scheme B (Physical width + ECSet impedance rule; CPWG Physical +
; Spacing class-class; differential XSection what-if only).
;
; Pure ASCII only. Entry procedures:
;   boomflow_XCross_GetCurrent()
;   boomflow_XCross_MatchRows(rowsList)
;   boomflow_XCross_Apply(layersList rowsList refreshDrc)

; -- JSON helpers -----------------------------------------------------------

procedure( boomflow_xcross_json_escape(str)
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

procedure( boomflow_xcross_json_str_raw(str)
    sprintf(nil "\"%s\"" boomflow_xcross_json_escape(if(stringp(str) then str else "")))
)

procedure( boomflow_xcross_json_num_raw(val)
let((num)
    num = if(numberp(val) then float(val) else 0.0)
    when(num == 0.0
        num = 0.0
    )
    sprintf(nil "%.6f" num)
)
)

procedure( boomflow_xcross_json_bool_raw(val)
    if(val then "true" else "false")
)

procedure( boomflow_xcross_json_err(msg)
    strcat("{\"ok\":false,\"error\":" boomflow_xcross_json_str_raw(msg) "}")
)

procedure( boomflow_xcross_kv_str(key val)
    strcat(boomflow_xcross_json_str_raw(key) ":" boomflow_xcross_json_str_raw(if(stringp(val) then val else "")))
)

procedure( boomflow_xcross_kv_num(key val)
    strcat(boomflow_xcross_json_str_raw(key) ":" boomflow_xcross_json_num_raw(val))
)

procedure( boomflow_xcross_kv_bool(key val)
    strcat(boomflow_xcross_json_str_raw(key) ":" boomflow_xcross_json_bool_raw(val))
)

procedure( boomflow_xcross_kv_raw(key raw)
    strcat(boomflow_xcross_json_str_raw(key) ":" raw)
)

procedure( boomflow_xcross_obj(parts)
    strcat("{" buildString(reverse(parts) ",") "}")
)

procedure( boomflow_xcross_arr(parts)
    strcat("[" buildString(reverse(parts) ",") "]")
)

procedure( boomflow_xcross_str_arr(vals)
let((parts)
    parts = nil
    when(listp(vals)
        foreach(val vals
            parts = cons(boomflow_xcross_json_str_raw(if(stringp(val) then val else "")), parts)
        )
    )
    boomflow_xcross_arr(parts)
)
)

; -- Basic helpers ----------------------------------------------------------

procedure( boomflow_xcross_as_str(val)
    cond(
        (stringp(val) val)
        (symbolp(val) sprintf(nil "%s" val))
        (numberp(val) sprintf(nil "%f" float(val)))
        (t "")
    )
)

procedure( boomflow_xcross_trim_str(val)
    boomflow_xcross_as_str(val)
)

procedure( boomflow_xcross_has_design()
let((ret)
    ret = errset(axlDBGetDesign() nil)
    if(ret && car(ret) then t else nil)
)
)

procedure( boomflow_xcross_current_design_name()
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

procedure( boomflow_xcross_drawing_path()
let((ret path)
    path = ""
    ret = errset(axlGetDrawingName() nil)
    when(ret && stringp(car(ret))
        path = car(ret)
    )
    path
)
)

procedure( boomflow_xcross_design_units_info()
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

procedure( boomflow_xcross_uu_to_mil(uuVal)
prog((raw)
    unless(numberp(uuVal)
        return(0.0)
    )
    raw = car(errset(axlMKSConvert(float(uuVal) "design" "mils") nil))
    unless(numberp(raw)
        raw = uuVal
    )
    return(float(raw))
)
)

procedure( boomflow_xcross_mil_to_uu(milVal)
prog((raw ret)
    unless(numberp(milVal)
        return(0.0)
    )
    ret = errset(axlMKSConvert(float(milVal) "mils") nil)
    raw = if(ret then car(ret) else nil)
    unless(numberp(raw)
        ret = errset(axlMKS2UU(sprintf(nil "%.9f mils" float(milVal))) nil)
        raw = if(ret then car(ret) else nil)
    )
    return(if(numberp(raw) then float(raw) else 0.0))
)
)

procedure( boomflow_xcross_design_modified()
prog((ret dsn)
    ret = errset(axlDBIsDesignModified() nil)
    when(ret
        return(car(ret))
    )
    dsn = axlDBGetDesign()
    return(if(dsn && car(errset(dsn->modified nil)) then t else nil))
)
)

; -- Glob matching (* and ? only, case-insensitive on board net names) -------

procedure( boomflow_xcross_glob_rec(pat str p s)
let((pl sl ch)
    pl = strlen(pat)
    sl = strlen(str)
    cond(
        ((p > pl) && (s > sl) t)
        ((p > pl) nil)
        ((substring(pat p 1) == "*")
            if(boomflow_xcross_glob_rec(pat str p + 1 s) then
                t
            else if(s <= sl then
                boomflow_xcross_glob_rec(pat str p s + 1)
            else
                nil
            )
        )
        )
        ((s > sl) nil)
        ((substring(pat p 1) == "?"
            || upperCase(substring(pat p 1)) == upperCase(substring(str s 1)))
            boomflow_xcross_glob_rec(pat str p + 1 s + 1)
        )
        (t nil)
    )
)
)

procedure( boomflow_xcross_glob_match(pat str)
    boomflow_xcross_glob_rec(upperCase(pat) upperCase(str) 1 1)
)

; -- XSection snapshot ------------------------------------------------------

; Fixed field order:
;  0 position, 1 number, 2 name, 3 layerType, 4 layerFunction, 5 material,
;  6 thicknessMil, 7 tolPlusMil, 8 tolMinusMil, 9 dk, 10 df, 11 conductivity,
; 12 widthMil, 13 diffSpacingMil, 14 diffCouplingType, 15 etchFactor,
; 16 negativeArtwork, 17 shield, 18 layerId, 19 siIgnore
procedure( boomflow_xcross_snapshot_layer(xs idx)
let((position number name layerType layerFunction material thickness tolPlus tolMinus
     dk df conductivity width diffSpacing diffCouplingType etchFactor
     negativeArtwork shield layerId siIgnore val)
    position = car(errset(xs->position nil))
    unless(fixp(position)
        position = idx
    )
    number = car(errset(xs->number nil))
    unless(fixp(number)
        number = position
    )
    name = boomflow_xcross_as_str(car(errset(xs->name nil)))
    layerFunction = boomflow_xcross_as_str(car(errset(xs->layerFunction nil)))
    layerType = boomflow_xcross_as_str(car(errset(xs->layerType nil)))
    when(layerType == "" && upperCase(layerFunction) == "SURFACE"
        layerType = "SURFACE"
    )
    material = boomflow_xcross_as_str(car(errset(xs->material nil)))
    val = car(errset(xs->thickness nil))
    thickness = boomflow_xcross_uu_to_mil(val)
    val = car(errset(xs->tolPlus nil))
    tolPlus = boomflow_xcross_uu_to_mil(val)
    val = car(errset(xs->tolMinus nil))
    tolMinus = boomflow_xcross_uu_to_mil(val)
    dk = boomflow_xcross_as_str(car(errset(xs->dielectricConst nil)))
    df = boomflow_xcross_as_str(car(errset(xs->lossTangent nil)))
    conductivity = boomflow_xcross_as_str(car(errset(xs->conductivity nil)))
    val = car(errset(xs->width nil))
    width = boomflow_xcross_uu_to_mil(val)
    val = car(errset(xs->diffSpacing nil))
    diffSpacing = boomflow_xcross_uu_to_mil(val)
    diffCouplingType = boomflow_xcross_as_str(car(errset(xs->diffCouplingType nil)))
    val = car(errset(xs->etchFactor nil))
    etchFactor = if(numberp(val) then fix(val) else 0)
    negativeArtwork = if(car(errset(xs->negativeArtwork nil)) then t else nil)
    shield = if(car(errset(xs->shield nil)) then t else nil)
    layerId = boomflow_xcross_as_str(car(errset(xs->layerId nil)))
    siIgnore = if(car(errset(xs->siIgnore nil)) then t else nil)
    list(position number name layerType layerFunction material thickness tolPlus tolMinus
         dk df conductivity width diffSpacing diffCouplingType etchFactor
         negativeArtwork shield layerId siIgnore)
)
)

procedure( boomflow_xcross_insert_layer_by_position(rows row)
let((cur out inserted)
    cur = rows
    out = nil
    inserted = nil
    while(cur
        when(!inserted && nth(0 row) < nth(0 car(cur))
            out = cons(row out)
            inserted = t
        )
        out = cons(car(cur) out)
        cur = cdr(cur)
    )
    when(!inserted
        out = cons(row out)
    )
    reverse(out)
)
)

procedure( boomflow_xcross_collect_stackup()
let((cnt xsList i xs layers totalMil thick sum snap)
    layers = nil
    cnt = car(errset(axlXSectionGet(nil 'count) nil))
    if(fixp(cnt) && cnt > 0 then
        for(i 0 cnt - 1
            xs = car(errset(axlXSectionGet(nil i) nil))
            when(xs
                snap = boomflow_xcross_snapshot_layer(xs i)
                layers = boomflow_xcross_insert_layer_by_position(layers snap)
            )
        )
    else
        xsList = car(errset(axlXSectionGet(nil 'all) nil))
        when(listp(xsList)
            i = 0
            foreach(xs xsList
                when(xs
                    snap = boomflow_xcross_snapshot_layer(xs i)
                    layers = boomflow_xcross_insert_layer_by_position(layers snap)
                )
                i = i + 1
            )
        )
    )
    totalMil = nil
    thick = car(errset(axlXSectionGet(nil 'thickness) nil))
    when(numberp(thick)
        totalMil = boomflow_xcross_uu_to_mil(thick)
    )
    unless(numberp(totalMil)
        sum = 0.0
        foreach(row layers
            sum = sum + nth(6 row)
        )
        totalMil = sum
    )
    list(layers totalMil length(layers))
)
)

procedure( boomflow_xcross_layer_json(snap)
let((parts)
    parts = list(
        boomflow_xcross_kv_num("position" nth(0 snap))
        boomflow_xcross_kv_num("number" nth(1 snap))
        boomflow_xcross_kv_str("name" nth(2 snap))
        boomflow_xcross_kv_str("layerType" nth(3 snap))
        boomflow_xcross_kv_str("layerFunction" nth(4 snap))
        boomflow_xcross_kv_str("material" nth(5 snap))
        boomflow_xcross_kv_num("thicknessMil" nth(6 snap))
        boomflow_xcross_kv_num("tolPlusMil" nth(7 snap))
        boomflow_xcross_kv_num("tolMinusMil" nth(8 snap))
        boomflow_xcross_kv_str("dk" nth(9 snap))
        boomflow_xcross_kv_str("df" nth(10 snap))
        boomflow_xcross_kv_str("conductivity" nth(11 snap))
        boomflow_xcross_kv_num("widthMil" nth(12 snap))
        boomflow_xcross_kv_num("diffSpacingMil" nth(13 snap))
        boomflow_xcross_kv_str("diffCouplingType" nth(14 snap))
        boomflow_xcross_kv_num("etchFactor" nth(15 snap))
        boomflow_xcross_kv_bool("negativeArtwork" nth(16 snap))
        boomflow_xcross_kv_bool("shield" nth(17 snap))
        boomflow_xcross_kv_str("layerId" nth(18 snap))
        boomflow_xcross_kv_bool("siIgnore" nth(19 snap))
    )
    boomflow_xcross_obj(parts)
)
)

; -- Context ----------------------------------------------------------------

procedure( boomflow_XCross_GetCurrent()
prog((dsn stack layers totalMil layerCount unitsInfo designName designPath
     readOnly modified locked lockInfo stackups stackupCount
     copperCount materials materialsJson layersJson type)
    unless(boomflow_xcross_has_design()
        return(boomflow_xcross_json_err("No design is open."))
    )
    dsn = axlDBGetDesign()
    designName = boomflow_xcross_current_design_name()
    designPath = boomflow_xcross_drawing_path()
    unitsInfo = boomflow_xcross_design_units_info()
    stack = boomflow_xcross_collect_stackup()
    layers = nth(0 stack)
    totalMil = nth(1 stack)
    layerCount = nth(2 stack)
    copperCount = 0
    foreach(row layers
        type = upperCase(nth(3 row))
        when(type == "CONDUCTOR" || type == "PLANE"
            copperCount = copperCount + 1
        )
    )
    stackups = car(errset(axlXSectionGet(nil 'stackups) nil))
    stackupCount = if(listp(stackups) then length(stackups) else 1)
    lockInfo = car(errset(axlXSectionGet(nil 'locked) nil))
    locked = if(lockInfo then t else nil)
    readOnly = if(car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
    modified = boomflow_xcross_design_modified()
    materials = car(errset(axlMaterialGet(nil) nil))
    materialsJson = boomflow_xcross_str_arr(materials)
    layersJson = boomflow_xcross_arr(mapcar(lambda((row) boomflow_xcross_layer_json(row)) layers))
    return(boomflow_xcross_obj(list(
        boomflow_xcross_kv_bool("ok" t)
        boomflow_xcross_kv_bool("xsectionApiAvailable" if(getd('axlXSectionGet) && getd('axlXSectionModify) && getd('axlXSectionSet) then t else nil))
        boomflow_xcross_kv_bool("cnsApiAvailable" if(getd('axlCNSEcsetGet) && getd('axlCNSSetPhysical) && getd('axlCNSSetSpacing) && getd('axlNetClassCreate) then t else nil))
        boomflow_xcross_kv_bool("highSpeedAvailable" if(getd('axlCNSEcsetValueGet) && getd('axlCNSEcsetValueCheck) then t else nil))
        boomflow_xcross_kv_str("designName" designName)
        boomflow_xcross_kv_str("designPath" designPath)
        boomflow_xcross_kv_str("units" nth(0 unitsInfo))
        boomflow_xcross_kv_num("accuracy" nth(1 unitsInfo))
        boomflow_xcross_kv_bool("readOnly" readOnly)
        boomflow_xcross_kv_bool("designModified" modified)
        boomflow_xcross_kv_bool("locked" locked)
        boomflow_xcross_kv_bool("singleStackup" stackupCount <= 1)
        boomflow_xcross_kv_num("stackupCount" stackupCount)
        boomflow_xcross_kv_num("layerCount" layerCount)
        boomflow_xcross_kv_num("copperLayerCount" copperCount)
        boomflow_xcross_kv_num("totalThicknessMil" totalMil)
        boomflow_xcross_kv_raw("layers" layersJson)
        boomflow_xcross_kv_raw("materials" materialsJson)
    )))
)
)

; -- Net / class / CSet helpers ---------------------------------------------

procedure( boomflow_xcross_find_net(name)
let((dsn nets found netName)
    found = nil
    dsn = axlDBGetDesign()
    nets = car(errset(dsn->nets nil))
    when(listp(nets) && stringp(name) && name != ""
        foreach(n nets
            when(n && !found
                netName = boomflow_xcross_as_str(car(errset(n->name nil)))
                when(upperCase(netName) == upperCase(name)
                    found = n
                )
            )
        )
    )
    found
)
)

procedure( boomflow_xcross_match_nets(patterns)
let((dsn nets matched netName hit pat)
    matched = nil
    when(listp(patterns) && patterns
        dsn = axlDBGetDesign()
        nets = car(errset(dsn->nets nil))
        when(listp(nets)
            foreach(n nets
                when(n
                    netName = boomflow_xcross_as_str(car(errset(n->name nil)))
                    when(netName != ""
                        hit = nil
                        foreach(pat patterns
                            when(stringp(pat) && pat != "" && boomflow_xcross_glob_match(pat netName)
                                hit = t
                            )
                        )
                        when(hit
                            matched = cons(n matched)
                        )
                    )
                )
            )
        )
    )
    reverse(matched)
)
)

procedure( boomflow_xcross_net_names(nets)
let((names)
    names = nil
    foreach(n nets
        when(n
            names = cons(boomflow_xcross_as_str(car(errset(n->name nil))) names)
        )
    )
    reverse(names)
)
)

procedure( boomflow_xcross_find_netclass(name)
let((dsn classes found ncName)
    found = nil
    dsn = axlDBGetDesign()
    classes = car(errset(dsn->netclass nil))
    when(listp(classes) && stringp(name) && name != ""
        foreach(nc classes
            when(nc && !found
                ncName = boomflow_xcross_as_str(car(errset(nc->name nil)))
                when(upperCase(ncName) == upperCase(name)
                    found = nc
                )
            )
        )
    )
    found
)
)

procedure( boomflow_xcross_ensure_netclass(name needPhysical needSpacing)
prog((nc domains dbid)
    nc = boomflow_xcross_find_netclass(name)
    if(nc then
        when(needPhysical && !car(errset(nc->physical nil))
            return(list(nil nil "existing netclass lacks physical domain"))
        )
        when(needSpacing && !car(errset(nc->spacing nil))
            return(list(nil nil "existing netclass lacks spacing domain"))
        )
        return(list(nc nil ""))
    )
    domains = nil
    when(needPhysical domains = cons('physical domains))
    when(needSpacing domains = cons('spacing domains))
    when(!domains
        return(list(nil nil "no domain requested"))
    )
    dbid = car(errset(axlNetClassCreate(name domains) nil))
    unless(dbid
        return(list(nil nil strcat("axlNetClassCreate failed for " name)))
    )
    return(list(dbid t ""))
)
)

procedure( boomflow_xcross_assign_net_domain(net nc domainStr)
prog((attrOk old oldName ok)
    attrOk = cond(
        (domainStr == "physical" car(errset(nc->physical nil)))
        (domainStr == "spacing" car(errset(nc->spacing nil)))
        (t car(errset(nc->electrical nil)))
    )
    unless(attrOk
        return(list(nil "" "target netclass lacks requested domain"))
    )
    old = cond(
        (domainStr == "physical" car(errset(axlNetClassGet(net 'physical nil))))
        (domainStr == "spacing" car(errset(axlNetClassGet(net 'spacing nil))))
        (t car(errset(axlNetClassGet(net 'electrical nil))))
    )
    if(old == nc then
        return(list(t "" ""))
    )
    oldName = ""
    when(old
        oldName = boomflow_xcross_as_str(car(errset(old->name nil)))
        ok = car(errset(axlNetClassRemove(old net) nil))
        unless(ok
            return(list(nil oldName strcat("failed to remove net from netclass " oldName)))
        )
    )
    ok = car(errset(axlNetClassAdd(nc net) nil))
    unless(ok
        when(old errset(axlNetClassAdd(old net) nil))
        return(list(nil oldName "failed to add net to target netclass"))
    )
    return(list(t oldName ""))
)
)

procedure( boomflow_xcross_cset_exists(domainStr name)
let((dom lst found)
    dom = cond(
        (domainStr == "physical" 'physical)
        (domainStr == "spacing" 'spacing)
        (domainStr == "sameNet" 'sameNet)
        (t 'electrical)
    )
    lst = car(errset(axlCnsList(dom) nil))
    found = nil
    when(listp(lst) && stringp(name) && name != ""
        foreach(x lst
            when(upperCase(boomflow_xcross_as_str(x)) == upperCase(name)
                found = t
            )
        )
    )
    found
)
)

procedure( boomflow_xcross_ensure_cset(domainStr name)
let((ok)
    if(boomflow_xcross_cset_exists(domainStr name) then
        t
    else
        ok = cond(
            (domainStr == "physical" car(errset(axlCNSCreate('physical name nil) nil)))
            (domainStr == "spacing" car(errset(axlCNSCreate('spacing name nil) nil)))
            (domainStr == "sameNet" car(errset(axlCNSCreate('sameNet name nil) nil)))
            (t nil)
        )
        if(ok && boomflow_xcross_cset_exists(domainStr name) then t else nil)
    )
)
)

procedure( boomflow_xcross_ensure_ecset(name)
prog((ec)
    ec = car(errset(axlCNSEcsetGet(name) nil))
    when(ec
        return(list(ec nil ""))
    )
    ec = car(errset(axlCNSEcsetCreate(name) nil))
    unless(ec
        return(list(nil nil strcat("axlCNSEcsetCreate failed for " name)))
    )
    return(list(ec t ""))
)
)

procedure( boomflow_xcross_get_prop(props targetName)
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

procedure( boomflow_xcross_set_prop(obj propName propVal)
let((addRes props val)
    addRes = errset(axlDBAddProp(list(obj) list(propName propVal)) nil)
    props = car(errset(axlDBGetProperties(obj) nil))
    val = boomflow_xcross_get_prop(props propName)
    if(stringp(val) && upperCase(val) == upperCase(propVal) then t else nil)
)
)

procedure( boomflow_xcross_ec_check_ok(ret)
    cond(
        (ret == t t)
        ((stringp(ret) && upperCase(ret) == "T") t)
        ((listp(ret) && car(ret) == t) t)
        ((ret && !stringp(ret) && !listp(ret)) t)
        (t nil)
    )
)

procedure( boomflow_xcross_impedance_symbol()
let((syms s found name)
    found = nil
    syms = car(errset(axlCNSEcsetValueGet(nil) nil))
    when(listp(syms)
        foreach(s syms
            name = upperCase(boomflow_xcross_as_str(s))
            when(!found && (name == "IMPEDANCE_RULE" || name == "IMPEDANCE")
                found = s
            )
        )
    )
    if(found then found else 'IMPEDANCE_RULE)
)
)

procedure( boomflow_xcross_rule_candidates(ruleValue)
let((cands noPct)
    cands = nil
    when(stringp(ruleValue) && ruleValue != ""
        cands = cons(ruleValue cands)
        when(substring(ruleValue strlen(ruleValue) 1) == "%"
            noPct = substring(ruleValue 1 strlen(ruleValue) - 1)
            cands = cons(noPct cands)
            cands = cons(strcat(noPct " %") cands)
        )
        when(substring(ruleValue strlen(ruleValue) 1) != "%"
            cands = cons(strcat(ruleValue "%") cands)
        )
    )
    reverse(cands)
)
)

procedure( boomflow_xcross_find_valid_rule(ruleValue)
prog((cands cand syms sym ret ok chosenVal chosenSym)
    chosenVal = ""
    chosenSym = nil
    syms = list(boomflow_xcross_impedance_symbol() 'IMPEDANCE_RULE 'Impedance)
    cands = boomflow_xcross_rule_candidates(ruleValue)
    foreach(sym syms
        when(!chosenSym
            foreach(cand cands
                when(!chosenSym
                    ret = errset(axlCNSEcsetValueCheck(sym cand) nil)
                    ok = if(ret then boomflow_xcross_ec_check_ok(car(ret)) else nil)
                    when(ok
                        chosenSym = sym
                        chosenVal = cand
                    )
                )
            )
        )
    )
    when(!chosenSym
        when(ruleValue != ""
            chosenSym = boomflow_xcross_impedance_symbol()
            chosenVal = ruleValue
            return(list(chosenSym chosenVal nil))
        )
    )
    return(list(chosenSym chosenVal t))
)
)

procedure( boomflow_xcross_num_same(a b)
    abs(float(a) - float(b)) <= 0.02
)

procedure( boomflow_xcross_str_same(a b)
    upperCase(boomflow_xcross_as_str(a)) == upperCase(boomflow_xcross_as_str(b))
)

procedure( boomflow_xcross_first_token(value)
let((s n i ch out done)
    s = boomflow_xcross_as_str(value)
    n = strlen(s)
    i = 1
    done = nil
    out = ""
    while(i <= n && !done
        ch = substring(s i 1)
        if(ch == " " || ch == "\t" || ch == "\r" || ch == "\n" then
            i = i + 1
        else
            done = t
        )
    )
    while(i <= n
        ch = substring(s i 1)
        if(ch == " " || ch == "\t" || ch == "\r" || ch == "\n" then
            i = n + 1
        else
            out = strcat(out ch)
            i = i + 1
        )
    )
    out
)
)

procedure( boomflow_xcross_optional_num_same(a b)
let((ta tb ra rb fa fb)
    ta = boomflow_xcross_first_token(a)
    tb = boomflow_xcross_first_token(b)
    if(ta == tb then
        t
    else if(ta == "" || tb == "" then
        nil
    else
        ra = errset(atof(ta) nil)
        rb = errset(atof(tb) nil)
        if(ra && rb && car(ra) && car(rb) then
            fa = float(car(ra))
            fb = float(car(rb))
            abs(fa - fb) <= 0.000001
        else
            nil
        )
    )
    )
)
)

; -- Layer apply helpers ----------------------------------------------------

procedure( boomflow_xcross_layer_within_tol(tmpl cur)
let((i a b same)
    same = t
    ; 5 material, 18 layerId: empty keeps current.
    foreach(i list(5 18)
        a = nth(i tmpl)
        b = nth(i cur)
        when(stringp(a) && a == ""
            a = b
        )
        unless(boomflow_xcross_str_same(a b)
            same = nil
        )
    )
    ; 9 dk, 10 df, 11 conductivity: empty keeps current; units ignored.
    foreach(i list(9 10 11)
        a = nth(i tmpl)
        b = nth(i cur)
        when(stringp(a) && a == ""
            a = b
        )
        unless(boomflow_xcross_optional_num_same(a b)
            same = nil
        )
    )
    ; 14 diffCouplingType: empty clears the what-if coupling type.
    unless(boomflow_xcross_str_same(nth(14 tmpl) nth(14 cur))
        same = nil
    )
    foreach(i list(6 7 8 12 13)
        unless(boomflow_xcross_num_same(nth(i tmpl) nth(i cur))
            same = nil
        )
    )
    ; etchFactor: 0 in template means keep current (or 90 fallback)
    when(nth(15 tmpl) > 0
        unless(fix(nth(15 tmpl)) == fix(nth(15 cur))
            same = nil
        )
    )
    foreach(i list(16 17 19)
        unless(if(nth(i tmpl) then t else nil) == if(nth(i cur) then t else nil)
            same = nil
        )
    )
    same
)
)

procedure( boomflow_xcross_effective_layer(tmpl cur)
let((ty isCopper etchVal)
    ty = upperCase(nth(3 tmpl))
    isCopper = if(ty == "CONDUCTOR" || ty == "PLANE" then t else nil)
    if(nth(15 tmpl) > 0 then
        etchVal = fix(nth(15 tmpl))
    else if(nth(15 cur) > 0 then
        etchVal = fix(nth(15 cur))
    else if(isCopper then
        etchVal = 90
    else
        etchVal = 0
    )
    )
    )
    list(
        nth(0 tmpl)
        nth(1 tmpl)
        nth(2 tmpl)
        nth(3 tmpl)
        nth(4 tmpl)
        if(nth(5 tmpl) != "" then nth(5 tmpl) else nth(5 cur))
        nth(6 tmpl)
        nth(7 tmpl)
        nth(8 tmpl)
        if(nth(9 tmpl) != "" then nth(9 tmpl) else nth(9 cur))
        if(nth(10 tmpl) != "" then nth(10 tmpl) else nth(10 cur))
        if(nth(11 tmpl) != "" then nth(11 tmpl) else nth(11 cur))
        nth(12 tmpl)
        nth(13 tmpl)
        if(nth(14 tmpl) != "" then nth(14 tmpl) else "")
        etchVal
        if(nth(16 tmpl) then t else nil)
        if(nth(17 tmpl) then t else nil)
        if(nth(18 tmpl) != "" then nth(18 tmpl) else nth(18 cur))
        if(nth(19 tmpl) then t else nil)
    )
)
)

; -- Structural layer creation helpers -------------------------------------

procedure( boomflow_xcross_rollback_created(created)
let((xs ok)
    ok = t
    when(listp(created)
        foreach(xs created
            when(xs
                unless(car(errset(axlXSectionDelete(xs) nil))
                    ok = nil
                )
            )
        )
    )
    ok
)
)

; -- Structural routing safety helpers -------------------------------------

procedure( boomflow_xcross_alist_bump(al key)
let((out found item count)
    out = nil
    found = nil
    foreach(item al
        if(!found && car(item) == key then
            count = cadr(item) + 1
            out = cons(list(key count) out)
            found = t
        else
            out = cons(item out)
        )
    )
    unless(found
        out = cons(list(key 1) out)
    )
    reverse(out)
)
)

procedure( boomflow_xcross_alist_get(al key)
let((val found)
    val = 0
    found = nil
    foreach(item al
        when(!found && car(item) == key
            val = cadr(item)
            found = t
        )
    )
    val
)
)

; Read-only routing/geometry fingerprint. Adding or editing stackup layers must
; never change these values.
procedure( boomflow_xcross_routing_fingerprint(layers)
prog((dsn nets netCount symbolCount shapeCount textCount statsList
     branchCount childCount pathCount viaCount pinCount childShapeCount otherCount
     layerCounts layerSummary nm cnt tp ly bs chs shapes)
    unless(boomflow_xcross_has_design()
        return(nil)
    )
    dsn = axlDBGetDesign()
    nets = car(errset(dsn->nets nil))
    unless(listp(nets)
        nets = nil
    )
    netCount = length(nets)
    symbolCount = length(car(errset(dsn->symbols nil)))
    textCount = length(car(errset(dsn->text nil)))
    shapes = car(errset(axlDBGetShapes(nil) nil))
    shapeCount = if(listp(shapes) then length(shapes) else 0)
    statsList = car(errset(axlDBGetDesignStats() nil))
    branchCount = 0
    childCount = 0
    pathCount = 0
    viaCount = 0
    pinCount = 0
    childShapeCount = 0
    otherCount = 0
    layerCounts = nil
    foreach(ni nets
        when(ni
            bs = car(errset(ni->branches nil))
            when(listp(bs)
                branchCount = branchCount + length(bs)
                foreach(bi bs
                    chs = if(bi then car(errset(bi->children nil)) else nil)
                    when(listp(chs)
                        foreach(ci chs
                            when(ci
                                childCount = childCount + 1
                                tp = upperCase(boomflow_xcross_as_str(car(errset(ci->objType nil))))
                                cond(
                                    (tp == "PATH"
                                        pathCount = pathCount + 1
                                        ly = upperCase(boomflow_xcross_as_str(car(errset(ci->layer nil))))
                                        layerCounts = boomflow_xcross_alist_bump(layerCounts ly)
                                    )
                                    (tp == "VIA" viaCount = viaCount + 1)
                                    (tp == "PIN" pinCount = pinCount + 1)
                                    (tp == "SHAPE" childShapeCount = childShapeCount + 1)
                                    (t otherCount = otherCount + 1)
                                )
                            )
                        )
                    )
                )
            )
        )
    )
    layerSummary = nil
    when(listp(layers)
        foreach(row layers
            nm = upperCase(boomflow_xcross_as_str(nth(2 row)))
            cnt = boomflow_xcross_alist_get(layerCounts strcat("ETCH/" nm))
            layerSummary = cons(list(nm cnt) layerSummary)
        )
        layerSummary = reverse(layerSummary)
    )
    return(list(
        if(listp(statsList) then statsList else nil)
        netCount symbolCount shapeCount textCount
        branchCount childCount pathCount viaCount pinCount childShapeCount otherCount
        layerSummary
    ))
)
)

; Compare existing layer identity/fields, ignoring position/number (indices 0,1).
procedure( boomflow_xcross_snap_identity_same(a b)
let((same i)
    same = if(listp(a) && listp(b) && length(a) >= 20 && length(b) >= 20 then t else nil)
    when(same
        for(i 2 19
            unless(equal(nth(i a) nth(i b))
                same = nil
            )
        )
    )
    same
)
)

procedure( boomflow_xcross_stack_same(a b)
let((same i)
    same = if(listp(a) && listp(b) && length(a) == length(b) then t else nil)
    when(same
        for(i 0 length(a) - 1
            unless(equal(nth(i a) nth(i b))
                same = nil
            )
        )
    )
    same
)
)

procedure( boomflow_xcross_rollback_verified(created beforeLayers)
let((ok after)
    ok = boomflow_xcross_rollback_created(created)
    when(ok
        after = nth(0 boomflow_xcross_collect_stackup())
        unless(boomflow_xcross_stack_same(beforeLayers after)
            ok = nil
        )
    )
    ok
)
)

procedure( boomflow_xcross_layer_name_taken(name layerType existingNames)
prog((key typ ret)
    key = upperCase(boomflow_xcross_as_str(name))
    typ = upperCase(boomflow_xcross_as_str(layerType))
    unless(key != ""
        return(nil)
    )
    when(member(key existingNames)
        return(t)
    )
    ret = errset(axlIsLayer(strcat("ETCH/" key)) nil)
    when(ret && car(ret)
        return(t)
    )
    ret = errset(axlXSectionGet(nil key) nil)
    when(ret && car(ret)
        return(t)
    )
    when(typ == "CONDUCTOR" || typ == "PLANE"
        foreach(prefix list("PIN/" "VIA CLASS/" "DRC ERROR CLASS/")
            ret = errset(axlIsLayer(strcat(prefix key)) nil)
            when(ret && car(ret)
                return(t)
            )
        )
    )
    return(nil)
)
)

procedure( boomflow_xcross_apply_failure_json(designName designPath beforeTotal afterTotal errMsg routingPreserved)
boomflow_xcross_obj(list(
    boomflow_xcross_kv_bool("ok" nil)
    boomflow_xcross_kv_str("designName" designName)
    boomflow_xcross_kv_str("designPath" designPath)
    boomflow_xcross_kv_raw("layers" "[]")
    boomflow_xcross_kv_raw("layerSummary" boomflow_xcross_obj(list(
        boomflow_xcross_kv_num("updated" 0)
        boomflow_xcross_kv_num("added" 0)
        boomflow_xcross_kv_num("failed" 0)
        boomflow_xcross_kv_num("skipped" 0)
    )))
    boomflow_xcross_kv_num("totalThicknessBeforeMil" beforeTotal)
    boomflow_xcross_kv_num("totalThicknessAfterMil" afterTotal)
    boomflow_xcross_kv_raw("impedanceRows" "[]")
    boomflow_xcross_kv_raw("impedanceSummary" boomflow_xcross_obj(list(
        boomflow_xcross_kv_num("applied" 0)
        boomflow_xcross_kv_num("failed" 0)
        boomflow_xcross_kv_num("skipped" 0)
    )))
    boomflow_xcross_kv_bool("drcOutOfDate" t)
    boomflow_xcross_kv_bool("designModified" t)
    boomflow_xcross_kv_raw("drcRefresh" boomflow_xcross_obj(list(
        boomflow_xcross_kv_bool("attempted" nil)
        boomflow_xcross_kv_bool("ok" nil)
        boomflow_xcross_kv_num("errorCount" 0)
    )))
    boomflow_xcross_kv_bool("changed" nil)
    boomflow_xcross_kv_bool("routingPreserved" routingPreserved)
    boomflow_xcross_kv_str("error" errMsg)
))
)

; tmpl uses the 21-field target layer payload (last field is the new-layer flag).
procedure( boomflow_xcross_create_layer_at(tmpl position)
prog((typ name fnc material def xs topXs ret)
    typ = upperCase(boomflow_xcross_as_str(nth(3 tmpl)))
    name = boomflow_xcross_as_str(nth(2 tmpl))
    fnc = upperCase(boomflow_xcross_as_str(nth(4 tmpl)))
    material = boomflow_xcross_as_str(nth(5 tmpl))
    def = nil
    xs = nil
    if(typ == "CONDUCTOR" || typ == "PLANE" then
        when(name == ""
            return(list(nil "new copper layer name is empty"))
        )
        ret = errset(axlXSectionModify(?name name ?layerType typ) nil)
        def = if(ret then car(ret) else nil)
        when(!def
            ret = errset(make_axlXSection(?name name ?layerType typ) nil)
            def = if(ret then car(ret) else nil)
        )
        unless(def
            return(list(nil "failed to build copper layer definition"))
        )
        ret = errset(axlXSectionCreate(nil position def) nil)
        xs = if(ret then car(ret) else nil)
        unless(xs
            return(list(nil "axlXSectionCreate returned nil"))
        )
        return(list(xs ""))
    else if(typ == "DIELECTRIC" then
        ret = errset(axlXSectionModify(?layerType "DIELECTRIC") nil)
        def = if(ret then car(ret) else nil)
        when(!def
            ret = errset(make_axlXSection(?layerType "DIELECTRIC") nil)
            def = if(ret then car(ret) else nil)
        )
        unless(def
            return(list(nil "failed to build dielectric layer definition"))
        )
        ret = errset(axlXSectionCreate(nil position def) nil)
        xs = if(ret then car(ret) else nil)
        unless(xs
            return(list(nil "axlXSectionCreate returned nil"))
        )
        return(list(xs ""))
    else if(typ == "MASK" then
        when(name == ""
            return(list(nil "new mask layer name is empty"))
        )
        topXs = car(errset(axlXSectionGet(nil "TOP") nil))
        unless(topXs
            return(list(nil "TOP layer not found while creating mask layer"))
        )
        ret = errset(axlXSectionCopy(topXs) nil)
        def = if(ret then car(ret) else nil)
        unless(def
            return(list(nil "axlXSectionCopy failed for mask layer definition"))
        )
        def->name = name
        def->layerType = "MASK"
        def->layerFunction = if(fnc != "" then fnc else "SOLDER_MASK")
        def->material = if(material != "" then material else "SOLDERMASK")
        ret = errset(axlXSectionCreate(nil position def) nil)
        xs = if(ret then car(ret) else nil)
        unless(xs
            return(list(nil "axlXSectionCreate returned nil"))
        )
        return(list(xs ""))
    else
        return(list(nil strcat("unsupported new layer type: " typ)))
    )
    )
    )
    return(list(nil "unsupported new layer type"))
)
)

procedure( boomflow_xcross_mismatch_json(field expected actual)
    boomflow_xcross_obj(list(
        boomflow_xcross_kv_str("field" field)
        boomflow_xcross_kv_str("expected" boomflow_xcross_as_str(expected))
        boomflow_xcross_kv_str("actual" boomflow_xcross_as_str(actual))
    ))
)

procedure( boomflow_xcross_apply_layer(tmpl i curSnap isNew)
prog((curName curPos curType layerTypeOk mat midSnap xs ds matOk setOk readSnap
     expected mismatches errMsg matNote thicknessUU plusUU minusUU widthUU diffUU
     negVal shieldVal siVal changed status parts m)
    curName = nth(2 curSnap)
    curPos = nth(0 curSnap)
    curType = nth(3 curSnap)
    layerTypeOk = upperCase(nth(3 tmpl)) == upperCase(curType)
    unless(layerTypeOk
        return(list(nil boomflow_xcross_obj(list(
            boomflow_xcross_kv_num("position" nth(0 curSnap))
            boomflow_xcross_kv_str("name" curName)
            boomflow_xcross_kv_str("layerType" curType)
            boomflow_xcross_kv_str("status" "skipped")
            boomflow_xcross_kv_str("reason" "layer type sequence mismatch")
            boomflow_xcross_kv_str("error" "")
            boomflow_xcross_kv_raw("mismatches" "[]")
        )) t))
    )
    unless(isNew
        when(boomflow_xcross_layer_within_tol(tmpl curSnap)
            return(list(nil boomflow_xcross_obj(list(
                boomflow_xcross_kv_num("position" nth(0 curSnap))
                boomflow_xcross_kv_str("name" curName)
                boomflow_xcross_kv_str("layerType" curType)
                boomflow_xcross_kv_str("status" "skipped")
                boomflow_xcross_kv_str("reason" "unchanged")
                boomflow_xcross_kv_str("error" "")
                boomflow_xcross_kv_raw("mismatches" "[]")
            )) t))
        )
    )

    errMsg = ""
    matNote = "kept"
    mat = nth(5 tmpl)
    xs = car(errset(axlXSectionGet(nil curPos) nil))
    when(!xs && curName != ""
        xs = car(errset(axlXSectionGet(nil curName) nil))
    )
    unless(xs
        return(list(nil boomflow_xcross_obj(list(
            boomflow_xcross_kv_num("position" nth(0 curSnap))
            boomflow_xcross_kv_str("name" curName)
            boomflow_xcross_kv_str("layerType" curType)
            boomflow_xcross_kv_str("status" "failed")
            boomflow_xcross_kv_str("reason" "")
            boomflow_xcross_kv_str("error" "layer not found in active cross section")
            boomflow_xcross_kv_raw("mismatches" "[]")
        )) t))
    )
    midSnap = curSnap
    when(mat != ""
        matNote = "set"
        ds = axlXSectionModify(?material mat)
        matOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(matOk
            errMsg = strcat(errMsg "material set failed; ")
        )
        xs = car(errset(axlXSectionGet(nil curPos) nil))
        when(!xs && curName != ""
            xs = car(errset(axlXSectionGet(nil curName) nil))
        )
        when(xs
            midSnap = boomflow_xcross_snapshot_layer(xs i)
        )
    )

    expected = boomflow_xcross_effective_layer(tmpl midSnap)
    thicknessUU = boomflow_xcross_mil_to_uu(nth(6 expected))
    plusUU = boomflow_xcross_mil_to_uu(nth(7 expected))
    minusUU = boomflow_xcross_mil_to_uu(nth(8 expected))
    widthUU = boomflow_xcross_mil_to_uu(nth(12 expected))
    diffUU = boomflow_xcross_mil_to_uu(nth(13 expected))
    negVal = if(nth(16 expected) then t else nil)
    shieldVal = if(nth(17 expected) then t else nil)
    siVal = if(nth(19 expected) then t else nil)

    unless(xs
        errMsg = strcat(errMsg "layer disappeared after material change; ")
        return(list(nil boomflow_xcross_obj(list(
            boomflow_xcross_kv_num("position" nth(0 curSnap))
            boomflow_xcross_kv_str("name" curName)
            boomflow_xcross_kv_str("layerType" curType)
            boomflow_xcross_kv_str("status" "failed")
            boomflow_xcross_kv_str("reason" "")
            boomflow_xcross_kv_str("error" errMsg)
            boomflow_xcross_kv_raw("mismatches" "[]")
        )) t))
    )

    ds = axlXSectionModify(
        ?thickness thicknessUU
        ?tolPlus plusUU
        ?tolMinus minusUU
        ?width widthUU
        ?diffSpacing diffUU
        ?diffCouplingType if(nth(14 expected) != "" then nth(14 expected) else nil)
        ?negativeArtwork negVal
        ?shield shieldVal
        ?siIgnore siVal
    )
    setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
    unless(setOk
        errMsg = strcat(errMsg "explicit field set failed; ")
    )
    when(setOk && fix(nth(15 expected)) > 0
        ds = axlXSectionModify(?etchFactor fix(nth(15 expected)))
        setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(setOk
            errMsg = strcat(errMsg "etchFactor set failed; ")
        )
    )
    when(setOk && nth(11 expected) != ""
        ds = axlXSectionModify(?conductivity nth(11 expected))
        setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(setOk
            errMsg = strcat(errMsg "conductivity set failed; ")
        )
    )
    when(setOk && nth(9 expected) != ""
        ds = axlXSectionModify(?dielectricConst nth(9 expected))
        setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(setOk
            errMsg = strcat(errMsg "dielectricConst set failed; ")
        )
    )
    when(setOk && nth(10 expected) != ""
        ds = axlXSectionModify(?lossTangent nth(10 expected))
        setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(setOk
            errMsg = strcat(errMsg "lossTangent set failed; ")
        )
    )
    when(setOk && nth(18 expected) != ""
        ds = axlXSectionModify(?layerId nth(18 expected))
        setOk = if(ds then car(errset(axlXSectionSet(xs ds) nil)) else nil)
        unless(setOk
            errMsg = strcat(errMsg "layerId set failed; ")
        )
    )

    xs = car(errset(axlXSectionGet(nil curPos) nil))
    when(!xs && curName != ""
        xs = car(errset(axlXSectionGet(nil curName) nil))
    )
    mismatches = nil
    when(xs
        readSnap = boomflow_xcross_snapshot_layer(xs i)
        ; 5 material
        when(nth(5 expected) != "" && !boomflow_xcross_str_same(nth(5 expected) nth(5 readSnap))
            mismatches = cons(boomflow_xcross_mismatch_json("material" nth(5 expected) nth(5 readSnap)) mismatches)
        )
        foreach(m list(list(6 "thicknessMil") list(7 "tolPlusMil") list(8 "tolMinusMil")
                        list(12 "widthMil") list(13 "diffSpacingMil"))
            unless(boomflow_xcross_num_same(nth(car(m) expected) nth(car(m) readSnap))
                mismatches = cons(boomflow_xcross_mismatch_json(cadr(m) nth(car(m) expected) nth(car(m) readSnap)) mismatches)
            )
        )
        foreach(m list(list(9 "dk") list(10 "df") list(11 "conductivity"))
            when(nth(car(m) expected) != "" && !boomflow_xcross_optional_num_same(nth(car(m) expected) nth(car(m) readSnap))
                mismatches = cons(boomflow_xcross_mismatch_json(cadr(m) nth(car(m) expected) nth(car(m) readSnap)) mismatches)
            )
        )
        unless(boomflow_xcross_str_same(nth(14 expected) nth(14 readSnap))
            mismatches = cons(boomflow_xcross_mismatch_json("diffCouplingType" nth(14 expected) nth(14 readSnap)) mismatches)
        )
        when(nth(18 expected) != "" && !boomflow_xcross_str_same(nth(18 expected) nth(18 readSnap))
            mismatches = cons(boomflow_xcross_mismatch_json("layerId" nth(18 expected) nth(18 readSnap)) mismatches)
        )
        when(fix(nth(15 expected)) > 0
            unless(fix(nth(15 expected)) == fix(nth(15 readSnap))
                mismatches = cons(boomflow_xcross_mismatch_json("etchFactor" nth(15 expected) nth(15 readSnap)) mismatches)
            )
        )
        foreach(m list(list(16 "negativeArtwork") list(17 "shield") list(19 "siIgnore"))
            unless(if(nth(car(m) expected) then t else nil) == if(nth(car(m) readSnap) then t else nil)
                mismatches = cons(boomflow_xcross_mismatch_json(cadr(m) nth(car(m) expected) nth(car(m) readSnap)) mismatches)
            )
        )
    )
    unless(xs
        mismatches = cons(boomflow_xcross_mismatch_json("readback" "layer readable" "not found") mismatches)
    )
    status = if(isNew then "added" else "updated")
    unless(setOk && mismatches == nil && errMsg == ""
        status = "failed"
    )
    parts = list(
        boomflow_xcross_kv_num("position" nth(0 curSnap))
        boomflow_xcross_kv_str("name" curName)
        boomflow_xcross_kv_str("layerType" curType)
        boomflow_xcross_kv_str("status" status)
        boomflow_xcross_kv_str("reason" "")
        boomflow_xcross_kv_str("error" errMsg)
        boomflow_xcross_kv_str("materialAction" matNote)
        boomflow_xcross_kv_raw("mismatches" boomflow_xcross_arr(mismatches))
    )
    return(list(nil boomflow_xcross_obj(parts)))
)
)

; -- Impedance row apply ----------------------------------------------------

procedure( boomflow_xcross_row_json(parts)
    boomflow_xcross_obj(parts)
)

procedure( boomflow_xcross_apply_row(row)
prog((id typ signalLayer referenceLayer width spacing target tol coupling groundNet
     patterns ecName pcName scName ncName groundNcName ruleValue isPrimaryEffective
     xsSig xsRef refType errors warnings notes matchedNets matchedNames matchedCount
     ecResult ec ecCreated ecErr chosen chosenSym chosenVal checkRet setOk readVal
     pcOk scOk widthUU spacingUU physRead spacRead readMil pcErrors scErrors
     ncResult nc ncCreated ncErr netErrors movedNotes boundNets netItem assignRes
     assignOld assignErr gndNet gndNc gndNcName gndCreated gndErr classTblSeek
     classTbl classTblOk classTblExisted classTblErr gndAddOk status parts
     ecNameOut pcNameOut scNameOut ncNameOut gndNcOut ecSymOut ecValOut ecReadOut
     errorText warningOnly noteText)

    id = nth(0 row)
    typ = nth(1 row)
    signalLayer = nth(2 row)
    referenceLayer = nth(3 row)
    width = nth(4 row)
    spacing = nth(5 row)
    target = nth(6 row)
    tol = nth(7 row)
    coupling = nth(8 row)
    groundNet = nth(9 row)
    patterns = nth(10 row)
    ecName = nth(11 row)
    pcName = nth(12 row)
    scName = nth(13 row)
    ncName = nth(14 row)
    groundNcName = nth(15 row)
    ruleValue = nth(16 row)
    isPrimaryEffective = nth(17 row)

    errors = nil
    warnings = nil
    notes = nil
    movedNotes = nil
    boundNets = nil
    ecNameOut = ""
    pcNameOut = ""
    scNameOut = ""
    ncNameOut = ""
    gndNcOut = ""
    ecSymOut = ""
    ecValOut = ""
    ecReadOut = ""

    unless(boomflow_xcross_has_design()
        return(boomflow_xcross_obj(list(
            boomflow_xcross_kv_str("id" id)
            boomflow_xcross_kv_str("type" typ)
            boomflow_xcross_kv_str("status" "failed")
            boomflow_xcross_kv_str("error" "No design is open.")
            boomflow_xcross_kv_raw("matchedNets" "[]")
            boomflow_xcross_kv_raw("boundNets" "[]")
            boomflow_xcross_kv_raw("moved" "[]")
            boomflow_xcross_kv_raw("warnings" "[]")
            boomflow_xcross_kv_raw("errors" "[\"No design is open.\"]")
            boomflow_xcross_kv_raw("notes" "[]")
        )))
    )

    xsSig = car(errset(axlXSectionGet(nil signalLayer) nil))
    unless(xsSig
        warnings = cons(strcat("signal layer not found: " signalLayer) warnings)
    )
    xsRef = car(errset(axlXSectionGet(nil referenceLayer) nil))
    if(!xsRef then
        errors = cons(strcat("reference layer not found: " referenceLayer) errors)
    else
        refType = upperCase(boomflow_xcross_as_str(car(errset(xsRef->layerType nil))))
        unless(refType == "PLANE"
            errors = cons(strcat("reference layer is not a PLANE layer: " referenceLayer) errors)
        )
    )

    matchedNets = boomflow_xcross_match_nets(patterns)
    matchedNames = boomflow_xcross_net_names(matchedNets)
    matchedCount = length(matchedNames)

    when(typ == "differential"
        ; Differential rows only use the XSection what-if fields written with the layer;
        ; target impedance is stored in the template/report, never as a fake rule.
        unless(upperCase(coupling) == "" || upperCase(coupling) == "EDGE"
            warnings = cons(strcat("unsupported diff coupling type '" coupling "', only EDGE is supported by 17.4 what-if") warnings)
        )
        when(matchedCount == 0 && listp(patterns) && patterns
            warnings = cons("no design networks matched networkPatterns" warnings)
        )
        notes = cons("Differential target impedance is stored in the template/report only; no native differential impedance ECSet rule is written (17.4 has no standalone differential impedance ECSet target)." notes)
        notes = cons("Use XSection what-if width/diffSpacing/EDGE plus Constraint Manager differential pair geometry (DIFFP_PRIMARY_GAP, MIN_LINE_WIDTH, etc.) for DRC." notes)
        status = if(isPrimaryEffective then "applied" else "stored_only")
        errorText = boomflow_xcross_join(errors)
        when(errors status = "failed")
        parts = list(
            boomflow_xcross_kv_str("id" id)
            boomflow_xcross_kv_str("type" typ)
            boomflow_xcross_kv_str("status" status)
            boomflow_xcross_kv_str("signalLayer" signalLayer)
            boomflow_xcross_kv_str("referenceLayer" referenceLayer)
            boomflow_xcross_kv_num("traceWidthMil" width)
            boomflow_xcross_kv_num("spacingMil" spacing)
            boomflow_xcross_kv_num("targetOhm" target)
            boomflow_xcross_kv_num("tolerancePercent" tol)
            boomflow_xcross_kv_bool("primaryEffective" isPrimaryEffective)
            boomflow_xcross_kv_str("action" if(isPrimaryEffective then "xsection_what_if" else "stored_only"))
            boomflow_xcross_kv_raw("matchedNets" boomflow_xcross_str_arr(matchedNames))
            boomflow_xcross_kv_num("matchedCount" matchedCount)
            boomflow_xcross_kv_raw("boundNets" "[]")
            boomflow_xcross_kv_raw("moved" "[]")
            boomflow_xcross_kv_raw("warnings" boomflow_xcross_str_arr(reverse(warnings)))
            boomflow_xcross_kv_raw("errors" boomflow_xcross_str_arr(reverse(errors)))
            boomflow_xcross_kv_raw("notes" boomflow_xcross_str_arr(reverse(notes)))
            boomflow_xcross_kv_str("error" errorText)
        )
        return(boomflow_xcross_obj(parts))
    )

    when(matchedCount == 0
        when(listp(patterns) && patterns
            warnings = cons("no design networks matched networkPatterns (zero matches)" warnings)
        )
        when(!listp(patterns) || !patterns
            warnings = cons("networkPatterns is empty; constraint objects are created but not bound to any net" warnings)
        )
    )

    if(typ == "single_ended" then
        ; --- ECSet IMPEDANCE_RULE ---
        ecResult = boomflow_xcross_ensure_ecset(ecName)
        ec = car(ecResult)
        ecCreated = cadr(ecResult)
        ecErr = caddr(ecResult)
        unless(ec
            errors = cons(if(stringp(ecErr) then ecErr else strcat("failed to create ECSet " ecName)) errors)
        )
        when(ec
            chosen = boomflow_xcross_find_valid_rule(ruleValue)
            chosenSym = car(chosen)
            chosenVal = cadr(chosen)
            checkRet = caddr(chosen)
            ecSymOut = boomflow_xcross_as_str(chosenSym)
            ecValOut = chosenVal
            unless(checkRet
                warnings = cons(strcat("axlCNSEcsetValueCheck did not confirm value '" chosenVal "', attempting write and readback") warnings)
            )
            setOk = car(errset(axlCNSEcsetValueSet(ec chosenSym chosenVal) nil))
            unless(setOk
                errors = cons(strcat("axlCNSEcsetValueSet failed for ECSet " ecName) errors)
            )
            when(setOk
                readVal = car(errset(axlCNSEcsetValueGet(ec chosenSym) nil))
                ecReadOut = boomflow_xcross_as_str(readVal)
                when(readVal == nil || ecReadOut == ""
                    errors = cons(strcat("ECSet readback empty for " ecName) errors)
                )
                when(ecReadOut != "" && upperCase(ecReadOut) != upperCase(chosenVal)
                    warnings = cons(strcat("ECSet readback normalized value: " ecReadOut) warnings)
                )
            )
        )
        ecNameOut = ecName

        ; --- Physical width CSet + bind properties to matched nets ---
        when(matchedCount > 0
            pcOk = boomflow_xcross_ensure_cset("physical" pcName)
            unless(pcOk
                errors = cons(strcat("failed to create physical CSet " pcName) errors)
            )
            when(pcOk
                widthUU = boomflow_xcross_mil_to_uu(width)
                setOk = car(errset(axlCNSSetPhysical(pcName signalLayer 'width_min widthUU) nil))
                unless(setOk errors = cons(strcat("set width_min failed for " pcName) errors))
                setOk = car(errset(axlCNSSetPhysical(pcName signalLayer 'width_max widthUU) nil))
                unless(setOk errors = cons(strcat("set width_max failed for " pcName) errors))
                physRead = car(errset(axlCNSGetPhysical(pcName signalLayer 'width_min) nil))
                when(numberp(physRead) && !boomflow_xcross_num_same(boomflow_xcross_uu_to_mil(physRead) width)
                    errors = cons(strcat("width_min readback mismatch on " pcName) errors)
                )
                pcNameOut = pcName
                foreach(netItem matchedNets
                    unless(boomflow_xcross_set_prop(netItem "ELECTRICAL_CONSTRAINT_SET" ecName)
                        errors = cons(strcat("failed to bind ELECTRICAL_CONSTRAINT_SET to net " boomflow_xcross_as_str(car(errset(netItem->name nil)))) errors)
                    )
                    unless(boomflow_xcross_set_prop(netItem "PHYSICAL_CONSTRAINT_SET" pcName)
                        errors = cons(strcat("failed to bind PHYSICAL_CONSTRAINT_SET to net " boomflow_xcross_as_str(car(errset(netItem->name nil)))) errors)
                    )
                )
            )
            when(pcOk && ec
                boundNets = matchedNets
            )
        )
        notes = cons("Single-ended landing: Physical width_min/width_max + Electrical ECSet IMPEDANCE_RULE value." notes)
        status = "applied"
        when(errors status = "failed")
    else if(typ == "coplanar" then
        ; --- CPWG: Physical width CSet + Spacing line_shape CSet + NetClass + Class-Class ---
        pcOk = boomflow_xcross_ensure_cset("physical" pcName)
        unless(pcOk
            errors = cons(strcat("failed to create physical CSet " pcName) errors)
        )
        scOk = boomflow_xcross_ensure_cset("spacing" scName)
        unless(scOk
            errors = cons(strcat("failed to create spacing CSet " scName) errors)
        )
        when(pcOk
            widthUU = boomflow_xcross_mil_to_uu(width)
            setOk = car(errset(axlCNSSetPhysical(pcName signalLayer 'width_min widthUU) nil))
            unless(setOk errors = cons(strcat("set width_min failed for " pcName) errors))
            setOk = car(errset(axlCNSSetPhysical(pcName signalLayer 'width_max widthUU) nil))
            unless(setOk errors = cons(strcat("set width_max failed for " pcName) errors))
            physRead = car(errset(axlCNSGetPhysical(pcName signalLayer 'width_min) nil))
            when(numberp(physRead) && !boomflow_xcross_num_same(boomflow_xcross_uu_to_mil(physRead) width)
                errors = cons(strcat("width_min readback mismatch on " pcName) errors)
            )
            pcNameOut = pcName
        )
        when(scOk
            spacingUU = boomflow_xcross_mil_to_uu(spacing)
            setOk = car(errset(axlCNSSetSpacing(scName signalLayer 'line_shape spacingUU) nil))
            unless(setOk errors = cons(strcat("set line_shape failed for " scName) errors))
            spacRead = car(errset(axlCNSGetSpacing(scName signalLayer 'line_shape) nil))
            when(numberp(spacRead) && !boomflow_xcross_num_same(boomflow_xcross_uu_to_mil(spacRead) spacing)
                errors = cons(strcat("line_shape readback mismatch on " scName) errors)
            )
            scNameOut = scName
        )

        when(matchedCount > 0
            ncResult = boomflow_xcross_ensure_netclass(ncName t t)
            nc = car(ncResult)
            ncCreated = cadr(ncResult)
            ncErr = caddr(ncResult)
            unless(nc
                errors = cons(if(stringp(ncErr) && ncErr != "" then ncErr else strcat("failed to ensure netclass " ncName)) errors)
            )
            when(nc
                ncNameOut = boomflow_xcross_as_str(car(errset(nc->name nil)))
                when(pcOk
                    unless(boomflow_xcross_set_prop(nc "PHYSICAL_CONSTRAINT_SET" pcName)
                        errors = cons(strcat("failed to set PHYSICAL_CONSTRAINT_SET on " ncNameOut) errors)
                    )
                )
                when(scOk
                    unless(boomflow_xcross_set_prop(nc "SPACING_CONSTRAINT_SET" scName)
                        errors = cons(strcat("failed to set SPACING_CONSTRAINT_SET on " ncNameOut) errors)
                    )
                )
                foreach(netItem matchedNets
                    let((netName)
                        netName = boomflow_xcross_as_str(car(errset(netItem->name nil)))
                        foreach(dom list("physical" "spacing")
                            assignRes = boomflow_xcross_assign_net_domain(netItem nc dom)
                            unless(car(assignRes)
                                errors = cons(strcat("net " netName " (" dom "): " caddr(assignRes)) errors)
                            )
                            when(car(assignRes) && cadr(assignRes) != ""
                                movedNotes = cons(strcat(netName ":" dom ":" cadr(assignRes)) movedNotes)
                            )
                        )
                    )
                    boundNets = cons(netItem boundNets)
                )
                boundNets = reverse(boundNets)

                ; Ground netclass + Class-Class (spacing only)
                if(stringp(groundNet) && groundNet != "" then
                    gndNet = boomflow_xcross_find_net(groundNet)
                    if(!gndNet then
                        warnings = cons(strcat("ground net not found: " groundNet) warnings)
                    else if(member(gndNet matchedNets) then
                        errors = cons(strcat("ground net is also matched by CPW signal patterns: " groundNet) errors)
                    else
                        gndNc = car(errset(axlNetClassGet(gndNet 'spacing nil) nil))
                        if(gndNc then
                            gndNcName = boomflow_xcross_as_str(car(errset(gndNc->name nil)))
                        else
                            gndNcName = groundNcName
                            if(gndNcName == "" then
                                gndNcName = strcat("XC_GND_" upperCase(ecName))
                            )
                            gndNc = boomflow_xcross_find_netclass(gndNcName)
                            unless(gndNc
                                gndNc = car(errset(axlNetClassCreate(gndNcName '(spacing)) nil))
                            )
                            unless(gndNc
                                errors = cons(strcat("failed to create ground netclass " gndNcName) errors)
                            )
                            when(gndNc
                                gndAddOk = car(errset(axlNetClassAdd(gndNc gndNet) nil))
                                unless(gndAddOk
                                    ; Might already be a member.
                                    gndAddOk = if(car(errset(axlNetClassGet(gndNet 'spacing nil) nil)) == gndNc then t else nil)
                                )
                                unless(gndAddOk
                                    errors = cons(strcat("failed to add ground net " groundNet " to " gndNcName) errors)
                                )
                            )
                        )
                        when(gndNc
                            gndNcOut = gndNcName
                            classTbl = car(errset(axlCnsClassTableSeek(nc gndNc nil) nil))
                            classTblExisted = if(classTbl then t else nil)
                            ; axlCnsClassTableCreate auto-creates missing CSets: ensure both CSets already exist above.
                            classTblOk = car(errset(axlCnsClassTableCreate(nc gndNc nil 'spacing scName) nil))
                            unless(classTblOk
                                errors = cons(strcat("axlCnsClassTableCreate failed for " ncNameOut " <-> " gndNcOut) errors)
                            )
                            when(classTblOk
                                notes = cons(strcat("Class-Class spacing entry " ncNameOut " <-> " gndNcOut " uses CSet " scName) notes)
                            )
                        )
                    )
                else
                    warnings = cons("groundNet is empty; CPW spacing class-class was skipped" warnings)
                )
            )
        )
        unless(matchedCount > 0
            warnings = cons("no networks matched CPW patterns; width/spacing CSets created but not bound to a NetClass or Class-Class" warnings)
        )
        )
        notes = cons("Coplanar (CPWG) landing: Physical width_min/width_max + Spacing line_shape minimum clearance through Class-Class; no IMPEDANCE_RULE ECSet is written." notes)
        notes = cons("Reference layer is validated as PLANE but XCross has no native signal-to-reference-layer field; spacing rules only guarantee minimum clearance. Recheck with Transmission Line Calculator (CPW/FGCPW) or Workflow Manager coplanar analysis." notes)
        when(stringp(referenceLayer) && referenceLayer != ""
            notes = cons(strcat("Reference layer recorded: " referenceLayer) notes)
        )
        status = "applied"
        when(errors status = "failed")
        when(status == "applied" && (warnings || matchedCount == 0) status = "partial")
    else
        errors = cons(strcat("unsupported impedance row type: " typ) errors)
        status = "failed"
    )
    )

    errorText = boomflow_xcross_join(errors)
    when(status == "partial" && errorText == "" && warnings
        errorText = boomflow_xcross_join(warnings)
    )
    parts = list(
        boomflow_xcross_kv_str("id" id)
        boomflow_xcross_kv_str("type" typ)
        boomflow_xcross_kv_str("status" status)
        boomflow_xcross_kv_str("signalLayer" signalLayer)
        boomflow_xcross_kv_str("referenceLayer" referenceLayer)
        boomflow_xcross_kv_num("traceWidthMil" width)
        boomflow_xcross_kv_num("spacingMil" spacing)
        boomflow_xcross_kv_num("targetOhm" target)
        boomflow_xcross_kv_num("tolerancePercent" tol)
        boomflow_xcross_kv_bool("primaryEffective" isPrimaryEffective)
        boomflow_xcross_kv_str("action" cond(
            (typ == "single_ended" "physical_width_ecset")
            (typ == "coplanar" "coplanar_physical_spacing")
            (t "stored_only")
        ))
        boomflow_xcross_kv_str("ecsetName" ecNameOut)
        boomflow_xcross_kv_str("ecsetSymbol" ecSymOut)
        boomflow_xcross_kv_str("ecsetValue" ecValOut)
        boomflow_xcross_kv_str("ecsetReadback" ecReadOut)
        boomflow_xcross_kv_bool("ecsetCreated" ecCreated)
        boomflow_xcross_kv_str("physicalCset" pcNameOut)
        boomflow_xcross_kv_str("spacingCset" scNameOut)
        boomflow_xcross_kv_str("netclassName" ncNameOut)
        boomflow_xcross_kv_str("groundNetclassName" gndNcOut)
        boomflow_xcross_kv_raw("matchedNets" boomflow_xcross_str_arr(matchedNames))
        boomflow_xcross_kv_num("matchedCount" matchedCount)
        boomflow_xcross_kv_raw("boundNets" boomflow_xcross_str_arr(boomflow_xcross_net_names(boundNets)))
        boomflow_xcross_kv_raw("moved" boomflow_xcross_str_arr(reverse(movedNotes)))
        boomflow_xcross_kv_raw("warnings" boomflow_xcross_str_arr(reverse(warnings)))
        boomflow_xcross_kv_raw("errors" boomflow_xcross_str_arr(reverse(errors)))
        boomflow_xcross_kv_raw("notes" boomflow_xcross_str_arr(reverse(notes)))
        boomflow_xcross_kv_str("error" errorText)
    )
    return(boomflow_xcross_obj(parts))
)
)

procedure( boomflow_xcross_join(strs)
let((out s)
    out = ""
    when(listp(strs)
        foreach(s strs
            when(stringp(s) && s != ""
                when(out != "" out = strcat(out "; "))
                out = strcat(out s)
            )
        )
    )
    out
)
)

; -- Preview row matching ---------------------------------------------------

; rowsList entries: (id patternsList groundNet)
procedure( boomflow_XCross_MatchRows(rowsList)
prog((parts rowsJson row)
    unless(boomflow_xcross_has_design()
        return(boomflow_xcross_json_err("No design is open."))
    )
    parts = nil
    foreach(row rowsList
        let((id patterns groundNet matched matchedNames gnd gndFound gndClass)
            id = nth(0 row)
            patterns = nth(1 row)
            groundNet = nth(2 row)
            matched = boomflow_xcross_match_nets(patterns)
            matchedNames = boomflow_xcross_net_names(matched)
            gndFound = nil
            gndClass = ""
            when(stringp(groundNet) && groundNet != ""
                gnd = boomflow_xcross_find_net(groundNet)
                when(gnd
                    gndFound = t
                    let((nc)
                        nc = car(errset(axlNetClassGet(gnd 'spacing nil) nil))
                        when(nc
                            gndClass = boomflow_xcross_as_str(car(errset(nc->name nil)))
                        )
                    )
                )
            )
            parts = cons(boomflow_xcross_obj(list(
                boomflow_xcross_kv_str("id" id)
                boomflow_xcross_kv_raw("matchedNets" boomflow_xcross_str_arr(matchedNames))
                boomflow_xcross_kv_num("matchedCount" length(matchedNames))
                boomflow_xcross_kv_bool("groundNetFound" gndFound)
                boomflow_xcross_kv_str("groundNetclassName" gndClass)
            )) parts)
        )
    )
    return(boomflow_xcross_obj(list(
        boomflow_xcross_kv_bool("ok" t)
        boomflow_xcross_kv_raw("rows" boomflow_xcross_arr(parts))
    )))
)
)

; -- Apply ------------------------------------------------------------------

; layersList entries use the 21-field target payload: the 20-field snapshot
; order plus a trailing new-layer flag (t for structural additions).
; rowsList entries: (id type signalLayer referenceLayer traceWidthMil spacingMil
;   targetOhm tolerancePercent couplingType groundNet patternsList ecName pcName
;   scName ncName groundNcName ruleValue primaryEffective)
procedure( boomflow_XCross_Apply(layersList rowsList refreshDrc)
prog((dsn designName designPath readOnly locked stackups stackupCount
     beforeStack beforeLayers beforeTotal afterStack afterLayers afterTotal
     structuralStack structuralLayers layerReports layerJson rowReports rowJson
     lcur i tmpl curSnap appliedLayer createdRes tmplNew createdDbids rollbackOk
     isNew existingOrdinal pendingNew gaps gapItem gapRows gapAnchor gapOrigPos
     gapRowIndex currentPos anyNew layerName layerType changed totalUpdated
     totalAdded totalFailed totalSkipped updatedRows failedRows skippedRows
     layerFailed rowFailed beforeFingerprint structuralFingerprint afterFingerprint
     routingPreserved existingNames seenIds idKey restored why layerOk existingCursor
     beforeRow errorText okVal
     rowItem rowRes drcRes drcCount drcOk drcState drcOutOfDate modified
     parts drcJson st)
    unless(boomflow_xcross_has_design()
        return(boomflow_xcross_json_err("No design is open."))
    )
    unless(getd('axlXSectionGet) && getd('axlXSectionModify) && getd('axlXSectionSet)
        return(boomflow_xcross_json_err("Allegro XSection API is unavailable in this environment."))
    )
    dsn = axlDBGetDesign()
    designName = boomflow_xcross_current_design_name()
    designPath = boomflow_xcross_drawing_path()
    readOnly = if(car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
    when(readOnly
        return(boomflow_xcross_json_err("The current design is read-only."))
    )
    stackups = car(errset(axlXSectionGet(nil 'stackups) nil))
    stackupCount = if(listp(stackups) then length(stackups) else 1)
    when(stackupCount > 1
        return(boomflow_xcross_json_err("Multiple stackups / rigid-flex designs are not supported by this tool."))
    )
    when(car(errset(axlXSectionGet(nil 'locked) nil))
        return(boomflow_xcross_json_err("The cross section is locked; unlock it in Allegro before applying a template."))
    )
    unless(listp(layersList) && layersList
        return(boomflow_xcross_json_err("Template contains no stackup layers."))
    )

    beforeStack = boomflow_xcross_collect_stackup()
    beforeLayers = nth(0 beforeStack)
    beforeTotal = nth(1 beforeStack)
    beforeFingerprint = boomflow_xcross_routing_fingerprint(beforeLayers)
    existingNames = nil
    foreach(row beforeLayers
        layerName = upperCase(boomflow_xcross_as_str(nth(2 row)))
        when(layerName != ""
            existingNames = cons(layerName existingNames)
        )
    )
    seenIds = nil
    foreach(tmpl layersList
        idKey = upperCase(boomflow_xcross_as_str(nth(18 tmpl)))
        when(idKey != ""
            when(member(idKey seenIds)
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                    strcat("Duplicate target layerId '" idKey "': layerId values must be unique across the resulting stackup.")
                    t))
            )
            seenIds = cons(idKey seenIds)
        )
        when(nth(20 tmpl)
            layerName = boomflow_xcross_as_str(nth(2 tmpl))
            layerType = upperCase(boomflow_xcross_as_str(nth(3 tmpl)))
            when((layerType == "CONDUCTOR" || layerType == "PLANE" || layerType == "MASK") && layerName == ""
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                    strcat("New " layerType " layer requires a name.")
                    t))
            )
            when(layerType != "DIELECTRIC" && boomflow_xcross_layer_name_taken(layerName layerType existingNames)
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                    strcat("Layer name '" layerName "' collides with an existing board layer or ETCH/PIN/VIA subclass; nothing was changed.")
                    t))
            )
        )
    )

    ; Keep every existing target row aligned in board order, and collect
    ; added target rows into gaps keyed by the next existing board layer.
    existingOrdinal = 0
    pendingNew = nil
    gaps = nil
    for(i 0 length(layersList) - 1
        tmpl = nth(i layersList)
        if(nth(20 tmpl) then
            pendingNew = cons(tmpl pendingNew)
        else
            lcur = nth(existingOrdinal beforeLayers)
            when(!lcur
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                    "Template structural layer mapping does not match the active board."
                    t))
            )
            unless(upperCase(nth(3 lcur)) == upperCase(nth(3 tmpl))
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                    sprintf(nil "Layer type mismatch at position %d: template '%s', board '%s'." existingOrdinal nth(3 tmpl) nth(3 lcur))
                    t))
            )
            when(pendingNew
                gaps = cons(list(existingOrdinal reverse(pendingNew)) gaps)
                pendingNew = nil
            )
            existingOrdinal = existingOrdinal + 1
        )
    )
    when(pendingNew
        return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
            "Template cannot add layers after the final stackup boundary."
            t))
    )
    unless(existingOrdinal == length(beforeLayers)
        return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
            sprintf(nil "Existing layer count mismatch: template keeps %d layers, board has %d." existingOrdinal length(beforeLayers))
            t))
    )
    anyNew = if(gaps then t else nil)
    createdDbids = nil
    when(anyNew
        unless(getd('axlXSectionCreate) && getd('axlXSectionCopy)
            return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal beforeTotal
                "Allegro XSection create APIs are unavailable; structural layer additions cannot be applied."
                t))
        )
    )

    ; gaps is in reverse anchor order (bottom-most anchor first), so earlier
    ; anchor positions stay unchanged while new layers are inserted above them.
    foreach(gapItem gaps
        gapAnchor = nth(0 gapItem)
        gapRows = nth(1 gapItem)
        lcur = nth(gapAnchor beforeLayers)
        gapOrigPos = nth(0 lcur)
        gapRowIndex = 0
        foreach(tmplNew gapRows
            currentPos = gapOrigPos + gapRowIndex
            createdRes = boomflow_xcross_create_layer_at(tmplNew currentPos)
            unless(car(createdRes)
                restored = boomflow_xcross_rollback_verified(createdDbids beforeLayers)
                afterTotal = nth(1 boomflow_xcross_collect_stackup())
                layerName = boomflow_xcross_as_str(nth(2 tmplNew))
                layerType = boomflow_xcross_as_str(nth(3 tmplNew))
                errorText = strcat(
                    sprintf(nil "Failed to create layer '%s' (%s) at position %d: " layerName layerType currentPos)
                    strcat(boomflow_xcross_as_str(cadr(createdRes))
                        if(restored then " (created layers rolled back; stackup verified unchanged)" else " (rollback incomplete; restore from pre-apply backup shown in the apply report)")))
                return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal afterTotal errorText restored))
            )
            createdDbids = cons(car(createdRes) createdDbids)
            gapRowIndex = gapRowIndex + 1
        )
    )

    structuralStack = boomflow_xcross_collect_stackup()
    structuralLayers = nth(0 structuralStack)
    afterTotal = nth(1 structuralStack)
    unless(length(structuralLayers) == length(layersList)
        restored = boomflow_xcross_rollback_verified(createdDbids beforeLayers)
        afterTotal = nth(1 boomflow_xcross_collect_stackup())
        errorText = strcat(
            sprintf(nil "Structural verification failed: template has %d layers, board now has %d." length(layersList) length(structuralLayers))
            if(restored then " (created layers rolled back; stackup verified unchanged)" else " (rollback incomplete; restore from pre-apply backup shown in the apply report)"))
        return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal afterTotal errorText restored))
    )
    layerOk = t
    why = ""
    existingCursor = 0
    for(i 0 length(layersList) - 1
        when(layerOk
            lcur = nth(i structuralLayers)
            tmpl = nth(i layersList)
            tmplNew = if(nth(20 tmpl) then t else nil)
            unless(lcur && upperCase(nth(3 lcur)) == upperCase(nth(3 tmpl))
                layerOk = nil
                why = sprintf(nil "Structural verification failed at position %d: template '%s', board '%s'." i nth(3 tmpl) if(lcur then nth(3 lcur) else "missing"))
            )
            when(layerOk && tmplNew
                if(upperCase(nth(3 tmpl)) == "DIELECTRIC" then
                    unless(nth(2 lcur) == ""
                        layerOk = nil
                        why = sprintf(nil "Structural verification failed at position %d: new dielectric layer is unexpectedly named '%s'." i nth(2 lcur))
                    )
                else
                    unless(boomflow_xcross_str_same(nth(2 lcur) nth(2 tmpl))
                        layerOk = nil
                        why = sprintf(nil "Structural verification failed at position %d: new layer name '%s' does not match expected '%s'." i nth(2 lcur) nth(2 tmpl))
                    )
                )
            )
            when(layerOk && !tmplNew
                beforeRow = nth(existingCursor beforeLayers)
                unless(beforeRow && boomflow_xcross_snap_identity_same(beforeRow lcur)
                    layerOk = nil
                    why = sprintf(nil "Structural verification failed: existing layer at target position %d changed identity or fields during structural layer creation." i)
                )
                existingCursor = existingCursor + 1
            )
        )
    )
    unless(layerOk
        restored = boomflow_xcross_rollback_verified(createdDbids beforeLayers)
        afterTotal = nth(1 boomflow_xcross_collect_stackup())
        errorText = strcat(why
            if(restored then " (created layers rolled back; stackup verified unchanged)" else " (rollback incomplete; restore from pre-apply backup shown in the apply report)"))
        return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal afterTotal errorText restored))
    )
    structuralFingerprint = boomflow_xcross_routing_fingerprint(beforeLayers)
    unless(equal(beforeFingerprint structuralFingerprint)
        restored = boomflow_xcross_rollback_verified(createdDbids beforeLayers)
        afterTotal = nth(1 boomflow_xcross_collect_stackup())
        errorText = strcat("Routing object fingerprint changed during structural layer creation; the operation was aborted."
            if(restored then " Created layers were rolled back and the stackup was verified unchanged." else " Rollback was incomplete; restore from the pre-apply backup before continuing."))
        return(boomflow_xcross_apply_failure_json(designName designPath beforeTotal afterTotal errorText restored))
    )
    changed = nil
    when(anyNew
        changed = t
    )

    layerFailed = nil
    layerReports = nil
    for(i 0 length(layersList) - 1
        tmpl = nth(i layersList)
        curSnap = nth(i structuralLayers)
        isNew = if(nth(20 tmpl) then t else nil)
        rowRes = boomflow_xcross_apply_layer(tmpl i curSnap isNew)
        appliedLayer = cadr(rowRes)
        layerReports = cons(appliedLayer layerReports)
        st = boomflow_xcross_extract_json_str(appliedLayer "status")
        when(st == "failed"
            layerFailed = t
        )
        when(st == "updated" || st == "added"
            changed = t
        )
    )
    layerReports = reverse(layerReports)

    rowFailed = nil
    rowReports = nil
    foreach(rowItem rowsList
        rowRes = boomflow_xcross_apply_row(rowItem)
        rowReports = cons(rowRes rowReports)
        st = boomflow_xcross_extract_json_str(rowRes "status")
        when(st == "failed"
            rowFailed = t
        )
        when(st == "applied" || st == "partial" || st == "stored_only"
            changed = t
        )
    )
    rowReports = reverse(rowReports)
    afterFingerprint = boomflow_xcross_routing_fingerprint(beforeLayers)
    routingPreserved = if(equal(beforeFingerprint afterFingerprint) then t else nil)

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

    afterStack = boomflow_xcross_collect_stackup()
    afterLayers = nth(0 afterStack)
    afterTotal = nth(1 afterStack)
    dsn = axlDBGetDesign()
    if(dsn then
        drcState = car(errset(dsn->drcState nil))
        drcOutOfDate = if(drcState == t then nil else t)
    else
        drcOutOfDate = t
    )
    modified = boomflow_xcross_design_modified()
    when(changed
        unless(modified
            modified = t
        )
    )

    totalUpdated = 0
    totalAdded = 0
    totalFailed = 0
    totalSkipped = 0
    updatedRows = 0
    failedRows = 0
    skippedRows = 0
    foreach(layerJson layerReports
        st = boomflow_xcross_extract_json_str(layerJson "status")
        cond(
            (st == "updated" totalUpdated = totalUpdated + 1)
            (st == "added" totalAdded = totalAdded + 1)
            (st == "failed" totalFailed = totalFailed + 1)
            (t totalSkipped = totalSkipped + 1)
        )
    )
    foreach(rowJson rowReports
        st = boomflow_xcross_extract_json_str(rowJson "status")
        cond(
            ((st == "applied" || st == "partial" || st == "stored_only") updatedRows = updatedRows + 1)
            ((st == "failed") failedRows = failedRows + 1)
            (t skippedRows = skippedRows + 1)
        )
    )
    drcJson = boomflow_xcross_obj(list(
        boomflow_xcross_kv_bool("attempted" refreshDrc)
        boomflow_xcross_kv_bool("ok" drcOk)
        boomflow_xcross_kv_num("errorCount" drcCount)
    ))
    okVal = t
    errorText = ""
    when(totalFailed > 0
        okVal = nil
        errorText = sprintf(nil "%d layer(s) failed to apply." totalFailed)
    )
    when(failedRows > 0
        okVal = nil
        when(errorText != "" errorText = strcat(errorText " "))
        errorText = strcat(errorText sprintf(nil "%d impedance row(s) failed to apply." failedRows))
    )
    unless(routingPreserved
        okVal = nil
        when(errorText != "" errorText = strcat(errorText " "))
        errorText = strcat(errorText "Routing object fingerprint changed during apply; restore the pre-apply backup before continuing.")
    )
    parts = list(
        boomflow_xcross_kv_bool("ok" okVal)
        boomflow_xcross_kv_str("designName" designName)
        boomflow_xcross_kv_str("designPath" designPath)
        boomflow_xcross_kv_raw("layers" boomflow_xcross_arr(layerReports))
        boomflow_xcross_kv_raw("layerSummary" boomflow_xcross_obj(list(
            boomflow_xcross_kv_num("updated" totalUpdated)
            boomflow_xcross_kv_num("added" totalAdded)
            boomflow_xcross_kv_num("failed" totalFailed)
            boomflow_xcross_kv_num("skipped" totalSkipped)
        )))
        boomflow_xcross_kv_num("totalThicknessBeforeMil" beforeTotal)
        boomflow_xcross_kv_num("totalThicknessAfterMil" afterTotal)
        boomflow_xcross_kv_raw("impedanceRows" boomflow_xcross_arr(rowReports))
        boomflow_xcross_kv_raw("impedanceSummary" boomflow_xcross_obj(list(
            boomflow_xcross_kv_num("applied" updatedRows)
            boomflow_xcross_kv_num("failed" failedRows)
            boomflow_xcross_kv_num("skipped" skippedRows)
        )))
        boomflow_xcross_kv_bool("drcOutOfDate" drcOutOfDate)
        boomflow_xcross_kv_bool("designModified" modified)
        boomflow_xcross_kv_raw("drcRefresh" drcJson)
        boomflow_xcross_kv_bool("changed" changed)
        boomflow_xcross_kv_bool("routingPreserved" routingPreserved)
        boomflow_xcross_kv_str("error" errorText)
    )
    return(boomflow_xcross_obj(parts))
)
)

; Tiny JSON string extractor for our own flat report objects.
procedure( boomflow_xcross_extract_json_str(jsonText key)
let((needle start len rest endPos)
    needle = strcat("\"" key "\":\"")
    start = 0
    len = strlen(jsonText)
    for(i 1 len - strlen(needle) + 1
        when(substring(jsonText i strlen(needle)) == needle
            start = i + strlen(needle)
        )
    )
    if(start == 0 then
        ""
    else
        endPos = start
        while(endPos <= len && substring(jsonText endPos 1) != "\""
            endPos = endPos + 1
        )
        substring(jsonText start endPos - start)
    )
)
)
