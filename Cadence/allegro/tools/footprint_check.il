; ============================================================================
; BoomFlow Footprint Check - Read-Only Board Geometry Extractor
; File: Cadence/allegro/tools/footprint_check.il
; Compatibility: Cadence Allegro PCB Editor SPB 17.4+ (High Speed)
;
; Read-only contract:
;   - Never modifies the design, symbol definitions, padstacks or selection.
;   - Returns small single-line JSON status from boomflow_FootprintCheck_ReadBoard(outPath)
;     and writes the full snapshot JSON to outPath (ASCII temp path).
; ============================================================================

unless(boundp('boomflow_fc_ctx)
	defvar(boomflow_fc_ctx nil)
)

; -- JSON / scalar helpers ---------------------------------------------------

procedure( boomflow_fc_json_escape(str)
	let((out ch len)
		if(!stringp(str) then
			""
		else
			if(!nindex(str "\\") && !nindex(str "\"") && !nindex(str "\n") && !nindex(str "\r") && !nindex(str "\t") then
				str
			else
				out = '()
				len = strlen(str)
				for(i 1 len
					ch = substring(str i 1)
					cond(
						(ch == "\\" out = cons("\\\\" out))
						(ch == "\"" out = cons("\\\"" out))
						(ch == "\n" out = cons("\\n" out))
						(ch == "\r" out = cons("\\r" out))
						(ch == "\t" out = cons("\\t" out))
						(t out = cons(ch out))
					)
				)
				buildString(reverse(out) "")
			)
		)
	)
)

procedure( boomflow_fc_json_str(str)
	sprintf(nil "\"%s\"" boomflow_fc_json_escape(if(stringp(str) then str else "")))
)

procedure( boomflow_fc_json_bool(val)
	if(val then "true" else "false")
)

procedure( boomflow_fc_json_int(val)
	sprintf(nil "%d" if(numberp(val) then fix(val) else 0))
)

procedure( boomflow_fc_json_num(val)
	let((fv)
		if(!numberp(val) then
			"0.0"
		else
			fv = float(val)
			cond(
				(fv != fv "0.0")
				(abs(fv) < 0.00005 "0.0")
				(t sprintf(nil "%.4f" fv))
			)
		)
	)
)

procedure( boomflow_fc_json_err(msg)
	strcat("{\"ok\":false,\"error\":" boomflow_fc_json_str(msg) "}")
)

procedure( boomflow_fc_as_str(val)
	cond(
		(stringp(val) val)
		(val == nil "")
		(t sprintf(nil "%s" val))
	)
)

procedure( boomflow_fc_trim(str)
	let((s len i j)
		if(!stringp(str) then
			""
		else
			s = str
			len = strlen(s)
			i = 1
			while(i <= len && member(substring(s i 1) '(" " "\t" "\r" "\n"))
				i++
			)
			j = len
			while(j >= i && member(substring(s j 1) '(" " "\t" "\r" "\n"))
				j--
			)
			if(i > j then "" else substring(s i (j - i + 1)))
		)
	)
)

procedure( boomflow_fc_to_float(val fallback)
	let((parsed)
		cond(
			(numberp(val) float(val))
			(stringp(val)
				parsed = errset(atof(val) nil)
				if(parsed && numberp(car(parsed)) then float(car(parsed)) else float(fallback))
			)
			(t float(fallback))
		)
	)
)

procedure( boomflow_fc_to_int(val fallback)
	let((parsed)
		cond(
			(numberp(val) fix(val))
			(stringp(val)
				parsed = errset(atoi(val) nil)
				if(parsed && numberp(car(parsed)) then fix(car(parsed)) else fix(fallback))
			)
			(t fix(fallback))
		)
	)
)

procedure( boomflow_fc_point_p(p)
	listp(p) && length(p) >= 2 && numberp(car(p)) && numberp(cadr(p))
)

procedure( boomflow_fc_bbox_p(bb)
	listp(bb) && length(bb) >= 2 && boomflow_fc_point_p(car(bb)) && boomflow_fc_point_p(cadr(bb))
)

; -- Unit / design helpers ---------------------------------------------------

procedure( boomflow_fc_mm_per_unit()
	let((res)
		res = car(errset(axlMKSConvert(1.0 "mm") nil))
		if(numberp(res) && res > 0.000001 then
			float(res)
		else
			39.37007874
		)
	)
)

procedure( boomflow_fc_to_mm(v)
	let((factor)
		factor = 0.0
		when(boomflow_fc_ctx && numberp(car(boomflow_fc_ctx))
			factor = float(car(boomflow_fc_ctx))
		)
		when(factor <= 0.000001
			factor = boomflow_fc_mm_per_unit()
		)
		if(numberp(v) then float(v) / factor else 0.0)
	)
)

procedure( boomflow_fc_has_design()
	let((ret)
		ret = errset(axlDBGetDesign() nil)
		if(ret && car(ret) then t else nil)
	)
)

procedure( boomflow_fc_current_design_name()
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

procedure( boomflow_fc_drawing_path()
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

procedure( boomflow_fc_design_units_info()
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

procedure( boomflow_fc_design_modified()
	let((dsn dirty)
		dsn = car(errset(axlDBGetDesign() nil))
		dirty = car(errset(axlDBIsDesignModified() nil))
		cond(
			(dirty == t t)
			(dsn && car(errset(dsn->modified nil)) t)
			(t nil)
		)
	)
)

procedure( boomflow_fc_design_read_only(dsn)
	if(dsn && car(errset(axlDBIsReadOnly(dsn) nil)) then t else nil)
)

; -- Pin pad / hole inspection -----------------------------------------------

; Returns list(padWidthMm padHeightMm figureName padValid)
procedure( boomflow_fc_pad_info(pin)
	prog((def pads dp best bestRank dpType dpFig dpLayer dpBb x1 y1 x2 y2 dpW dpH rank)
		best = nil
		bestRank = 9
		def = nil
		when(pin
			def = car(errset(pin->definition nil))
			unless(def
				def = car(errset(axlLoadPadstack(car(errset(pin->name nil))) nil))
			)
		)
		when(def
			pads = car(errset(def->pads nil))
			when(listp(pads)
				foreach(dp pads
					when(dp
						dpType = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(dp->type nil)))))
						dpFig = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(dp->figureName nil)))))
						dpLayer = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(dp->layer nil)))))
						dpBb = car(errset(dp->bBox nil))
						when(dpType == "REGULAR" && dpFig != "" && dpFig != "NULL" && boomflow_fc_bbox_p(dpBb)
							x1 = float(caar(dpBb))
							y1 = float(cadar(dpBb))
							x2 = float(caadr(dpBb))
							y2 = float(cadadr(dpBb))
							dpW = abs(x2 - x1)
							dpH = abs(y2 - y1)
							when(dpW > 0.0001 && dpH > 0.0001
								rank = 4
								cond(
									(dpLayer == "ETCH/TOP" rank = 0)
									(dpLayer == "ETCH/BOTTOM" rank = 1)
									(nindex(dpLayer "ETCH/") rank = 2)
									(t rank = 3)
								)
								when(rank < bestRank
									bestRank = rank
									best = list(boomflow_fc_to_mm(dpW) boomflow_fc_to_mm(dpH) dpFig t)
								)
							)
						)
					)
				)
			)
		)
		return(if(best then best else list(0.0 0.0 "" nil)))
	)
)

; Returns list(holeType drillDiameterMm drillWidthMm drillHeightMm plating usage)
procedure( boomflow_fc_hole_info(pin def)
	let((pDef holeType usage plating dia dw dh)
		holeType = ""
		usage = ""
		plating = ""
		dia = 0.0
		dw = 0.0
		dh = 0.0
		pDef = def
		unless(pDef
			when(pin pDef = car(errset(axlLoadPadstack(car(errset(pin->name nil))) nil)))
		)
		when(pDef
			holeType = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(pDef->holeType nil)))))
			usage = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(pDef->usage nil)))))
			plating = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(pDef->plating nil)))))
			dia = boomflow_fc_to_mm(car(errset(pDef->drillDiameter nil)))
			dw = boomflow_fc_to_mm(car(errset(pDef->drillSizeWidth nil)))
			dh = boomflow_fc_to_mm(car(errset(pDef->drillSizeHeight nil)))
		)
		list(holeType dia dw dh plating usage)
	)
)

procedure( boomflow_fc_pin_json(pin)
	let((num ps xy x y rot through mech pInfo padW padH fig padValid
	     def hInfo holeType dia dw dh plating usage)
		unless(pin
			return("null")
		)
		num = boomflow_fc_trim(boomflow_fc_as_str(car(errset(pin->number nil))))
		ps = boomflow_fc_trim(boomflow_fc_as_str(car(errset(pin->name nil))))
		xy = car(errset(pin->xy nil))
		x = 0.0
		y = 0.0
		when(boomflow_fc_point_p(xy)
			x = boomflow_fc_to_mm(car(xy))
			y = boomflow_fc_to_mm(cadr(xy))
		)
		rot = boomflow_fc_to_float(car(errset(pin->rotation nil)) 0.0)
		through = car(errset(pin->isThrough nil))
		mech = car(errset(pin->isMech nil))
		pInfo = boomflow_fc_pad_info(pin)
		padW = nth(0 pInfo)
		padH = nth(1 pInfo)
		fig = nth(2 pInfo)
		padValid = nth(3 pInfo)
		def = car(errset(pin->definition nil))
		hInfo = boomflow_fc_hole_info(pin def)
		holeType = nth(0 hInfo)
		dia = nth(1 hInfo)
		dw = nth(2 hInfo)
		dh = nth(3 hInfo)
		plating = nth(4 hInfo)
		usage = nth(5 hInfo)
		strcat(
			"{"
			"\"number\":" boomflow_fc_json_str(num) ","
			"\"padstack\":" boomflow_fc_json_str(ps) ","
			"\"xMm\":" boomflow_fc_json_num(x) ","
			"\"yMm\":" boomflow_fc_json_num(y) ","
			"\"rotationDeg\":" boomflow_fc_json_num(rot) ","
			"\"isThrough\":" boomflow_fc_json_bool(through) ","
			"\"isMechanical\":" boomflow_fc_json_bool(mech) ","
			"\"padWidthMm\":" boomflow_fc_json_num(padW) ","
			"\"padHeightMm\":" boomflow_fc_json_num(padH) ","
			"\"padFigure\":" boomflow_fc_json_str(fig) ","
			"\"padValid\":" boomflow_fc_json_bool(padValid) ","
			"\"holeType\":" boomflow_fc_json_str(holeType) ","
			"\"drillDiameterMm\":" boomflow_fc_json_num(dia) ","
			"\"drillWidthMm\":" boomflow_fc_json_num(dw) ","
			"\"drillHeightMm\":" boomflow_fc_json_num(dh) ","
			"\"plating\":" boomflow_fc_json_str(plating) ","
			"\"padstackUsage\":" boomflow_fc_json_str(usage)
			"}"
		)
	)
)


; -- Geometry / refdes text JSON helpers --------------------------------------

procedure( boomflow_fc_bbox_json_mm(bb)
	prog((x1 y1 x2 y2 loX hiX loY hiY)
		if(!boomflow_fc_bbox_p(bb) then
			return("null")
		)
		x1 = boomflow_fc_to_mm(caar(bb))
		y1 = boomflow_fc_to_mm(cadar(bb))
		x2 = boomflow_fc_to_mm(caadr(bb))
		y2 = boomflow_fc_to_mm(cadadr(bb))
		loX = if(x1 <= x2 then x1 else x2)
		hiX = if(x1 <= x2 then x2 else x1)
		loY = if(y1 <= y2 then y1 else y2)
		hiY = if(y1 <= y2 then y2 else y1)
		return(sprintf(nil "{\"minXMm\":%s,\"minYMm\":%s,\"maxXMm\":%s,\"maxYMm\":%s}"
			boomflow_fc_json_num(loX)
			boomflow_fc_json_num(loY)
			boomflow_fc_json_num(hiX)
			boomflow_fc_json_num(hiY)
		))
	)
)

procedure( boomflow_fc_opt_mm_json(val)
	if(numberp(val) then
		boomflow_fc_json_num(boomflow_fc_to_mm(val))
	else
		"null"
	)
)

procedure( boomflow_fc_segment_fields_json(x1 y1 x2 y2 width isCirc cx cy radius kind)
	strcat(
		"{"
		"\"kind\":" boomflow_fc_json_str(kind) ","
		"\"x1Mm\":" boomflow_fc_json_num(x1) ","
		"\"y1Mm\":" boomflow_fc_json_num(y1) ","
		"\"x2Mm\":" boomflow_fc_json_num(x2) ","
		"\"y2Mm\":" boomflow_fc_json_num(y2) ","
		"\"widthMm\":" boomflow_fc_json_num(width) ","
		"\"isCircle\":" boomflow_fc_json_bool(isCirc) ","
		"\"centerXMm\":" boomflow_fc_opt_mm_json(cx) ","
		"\"centerYMm\":" boomflow_fc_opt_mm_json(cy) ","
		"\"radiusMm\":" boomflow_fc_opt_mm_json(radius)
		"}"
	)
)

procedure( boomflow_fc_segment_json(seg)
	prog((st x1 y1 x2 y2 width isCirc center cx cy radius ot kind)
		if(!seg then
			return("")
		)
		st = car(errset(seg->startEnd nil))
		if(!boomflow_fc_bbox_p(st) then
			return("")
		)
		x1 = boomflow_fc_to_mm(caar(st))
		y1 = boomflow_fc_to_mm(cadar(st))
		x2 = boomflow_fc_to_mm(caadr(st))
		y2 = boomflow_fc_to_mm(cadadr(st))
		width = boomflow_fc_to_mm(car(errset(seg->width nil)))
		isCirc = car(errset(seg->isCircle nil))
		center = car(errset(seg->xy nil))
		cx = nil
		cy = nil
		when(boomflow_fc_point_p(center)
			cx = car(center)
			cy = cadr(center)
		)
		radius = car(errset(seg->radius nil))
		ot = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(seg->objType nil)))))
		kind = if(ot == "ARC" || isCirc then "arc" else "line")
		return(boomflow_fc_segment_fields_json(x1 y1 x2 y2 width isCirc cx cy radius kind))
	)
)

procedure( boomflow_fc_geometry_object_json(obj idx)
	prog((layer layerUp ot bb segs segParts segCount truncated segLimit side id sj st)
		if(!obj then
			return("")
		)
		layer = boomflow_fc_trim(boomflow_fc_as_str(car(errset(obj->layer nil))))
		layerUp = upperCase(layer)
		if(layer == "" || !index(layerUp "PACKAGE GEOMETRY/") then
			return("")
		)
		unless(index(layerUp "PLACE_BOUND") || index(layerUp "ASSEMBLY") || index(layerUp "SILKSCREEN")
			return("")
		)
		bb = car(errset(obj->bBox nil))
		if(!boomflow_fc_bbox_p(bb) then
			return("")
		)
		segLimit = 512
		segs = car(errset(obj->segments nil))
		segParts = '()
		segCount = 0
		when(listp(segs)
			foreach(seg segs
				when(seg
					segCount++
					when(segCount <= segLimit
						sj = boomflow_fc_segment_json(seg)
						when(sj != ""
							segParts = cons(sj segParts)
						)
					)
				)
			)
		)
		when(segCount == 0
			st = car(errset(obj->startEnd nil))
			when(boomflow_fc_bbox_p(st)
				sj = boomflow_fc_segment_fields_json(
					boomflow_fc_to_mm(caar(st))
					boomflow_fc_to_mm(cadar(st))
					boomflow_fc_to_mm(caadr(st))
					boomflow_fc_to_mm(cadadr(st))
					boomflow_fc_to_mm(car(errset(obj->width nil)))
					nil nil nil nil "line"
				)
				when(sj != ""
					segParts = cons(sj segParts)
					segCount = 1
				)
			)
		)
		truncated = segCount > segLimit
		ot = lowerCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(obj->objType nil)))))
		when(ot == "" ot = "shape")
		side = if(index(layerUp "_BOTTOM") then "BOTTOM" else "TOP")
		id = sprintf(nil "geom_%d" idx)
		return(strcat(
			"{"
			"\"id\":" boomflow_fc_json_str(id) ","
			"\"layer\":" boomflow_fc_json_str(layer) ","
			"\"side\":" boomflow_fc_json_str(side) ","
			"\"objectKind\":" boomflow_fc_json_str(ot) ","
			"\"bbox\":" boomflow_fc_bbox_json_mm(bb) ","
			"\"segments\":[" buildString(reverse(segParts) ",") "],"
			"\"segmentCount\":" boomflow_fc_json_int(segCount) ","
			"\"truncated\":" boomflow_fc_json_bool(truncated) ","
			"\"shapeOnly\":" boomflow_fc_json_bool(segCount == 0) ","
			"\"isCircle\":false"
			"}"
		))
	)
)

procedure( boomflow_fc_package_geometry_json(sym)
	let((parts count obj tal)
		parts = '()
		count = 0
		when(sym
			foreach(obj or(car(errset(sym->children nil)) nil)
				when(obj && count < 512
					let((layer otp)
						layer = upperCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(obj->layer nil)))))
						otp = lowerCase(boomflow_fc_trim(boomflow_fc_as_str(car(errset(obj->objType nil)))))
						when(index(layer "PACKAGE GEOMETRY/") && (index(layer "PLACE_BOUND") || index(layer "ASSEMBLY") || index(layer "SILKSCREEN")) && otp != "text"
							count++
							tal = boomflow_fc_geometry_object_json(obj count)
							when(tal != ""
								parts = cons(tal parts)
							)
						)
					)
				)
			)
		)
		strcat("[" buildString(reverse(parts) ",") "]")
	)
)

procedure( boomflow_fc_text_json(tx)
	prog((layer txt xy x y rot mir bb bbJson tbStr tbParam h w lw cs metricsValid)
		if(!tx then
			return("")
		)
		layer = boomflow_fc_trim(boomflow_fc_as_str(car(errset(tx->layer nil))))
		unless(index(upperCase(layer) "REF DES/")
			return("")
		)
		txt = boomflow_fc_as_str(car(errset(tx->text nil)))
		xy = car(errset(tx->xy nil))
		x = 0.0
		y = 0.0
		when(boomflow_fc_point_p(xy)
			x = boomflow_fc_to_mm(car(xy))
			y = boomflow_fc_to_mm(cadr(xy))
		)
		rot = boomflow_fc_to_float(car(errset(tx->rotation nil)) 0.0)
		mir = car(errset(tx->isMirrored nil))
		bb = car(errset(tx->bBox nil))
		bbJson = if(boomflow_fc_bbox_p(bb) then boomflow_fc_bbox_json_mm(bb) else "null")
		h = 0.0
		w = 0.0
		lw = 0.0
		cs = 0.0
		tbStr = boomflow_fc_as_str(car(errset(tx->textBlock nil)))
		when(stringp(tbStr) && tbStr != ""
			tbParam = car(errset(axlGetParam(strcat("paramTextBlock:" tbStr)) nil))
			when(tbParam
				h = boomflow_fc_to_mm(car(errset(tbParam->height nil)))
				w = boomflow_fc_to_mm(car(errset(tbParam->width nil)))
				lw = boomflow_fc_to_mm(car(errset(tbParam->photoWidth nil)))
				cs = boomflow_fc_to_mm(car(errset(tbParam->charSpace nil)))
			)
		)
		metricsValid = (h > 0.0001 && lw > 0.0001)
		return(strcat(
			"{"
			"\"refdes\":\"\","
			"\"layer\":" boomflow_fc_json_str(layer) ","
			"\"text\":" boomflow_fc_json_str(txt) ","
			"\"xMm\":" boomflow_fc_json_num(x) ","
			"\"yMm\":" boomflow_fc_json_num(y) ","
			"\"rotationDeg\":" boomflow_fc_json_num(rot) ","
			"\"mirrored\":" boomflow_fc_json_bool(mir) ","
			"\"bbox\":" bbJson ","
			"\"hasBbox\":" boomflow_fc_json_bool(boomflow_fc_bbox_p(bb)) ","
			"\"heightMm\":" boomflow_fc_json_num(h) ","
			"\"lineWidthMm\":" boomflow_fc_json_num(lw) ","
			"\"widthMm\":" boomflow_fc_json_num(w) ","
			"\"charSpaceMm\":" boomflow_fc_json_num(cs) ","
			"\"metricsValid\":" boomflow_fc_json_bool(metricsValid)
			"}"
		))
	)
)

procedure( boomflow_fc_instance_texts_json(sym)
	let((parts count tj)
		parts = '()
		count = 0
		when(sym
			foreach(tx or(car(errset(axlDBGetAttachedText(sym) nil)) nil)
				when(tx && count < 32
					tj = boomflow_fc_text_json(tx)
					when(tj != ""
						count++
						parts = cons(tj parts)
					)
				)
			)
		)
		strcat("[" buildString(reverse(parts) ",") "]")
	)
)

procedure( boomflow_fc_model3d_json()
	strcat(
		"{"
		"\"available\":false,"
		"\"present\":false,"
		"\"envelopeXMm\":null,"
		"\"envelopeYMm\":null,"
		"\"envelopeZMm\":null,"
		"\"offsetXMm\":null,"
		"\"offsetYMm\":null,"
		"\"offsetZMm\":null,"
		"\"rotationDeg\":null,"
		"\"scale\":null,"
		"\"reasonCode\":\"model3d_unavailable\","
		"\"reasonDetail\":" boomflow_fc_json_str("3D model metadata is not exposed by the read-only Allegro SKILL snapshot.") ","
		"\"source\":\"allegro_skill\""
		"}"
	)
)

procedure( boomflow_fc_refdes(comp sym)
	let((ref)
		ref = car(errset(comp->name nil))
		unless(stringp(ref) && strlen(boomflow_fc_trim(ref)) > 0
			ref = when(sym car(errset(sym->refdes nil)))
		)
		boomflow_fc_trim(boomflow_fc_as_str(ref))
	)
)

procedure( boomflow_fc_instance_json(comp)
	let((sym ref xy x y rot mir layer)
		sym = car(errset(comp->symbol nil))
		ref = boomflow_fc_refdes(comp sym)
		xy = car(errset(sym->xy nil))
		x = 0.0
		y = 0.0
		when(boomflow_fc_point_p(xy)
			x = boomflow_fc_to_mm(car(xy))
			y = boomflow_fc_to_mm(cadr(xy))
		)
		rot = boomflow_fc_to_float(car(errset(sym->rotation nil)) 0.0)
		mir = car(errset(sym->isMirrored nil))
		layer = if(mir then "BOTTOM" else "TOP")
		strcat(
			"{"
			"\"refdes\":" boomflow_fc_json_str(ref) ","
			"\"layer\":" boomflow_fc_json_str(layer) ","
			"\"xMm\":" boomflow_fc_json_num(x) ","
			"\"yMm\":" boomflow_fc_json_num(y) ","
			"\"rotationDeg\":" boomflow_fc_json_num(rot) ","
			"\"mirrored\":" boomflow_fc_json_bool(mir) ","
			"\"texts\":" boomflow_fc_instance_texts_json(sym)
			"}"
		)
	)
)

procedure( boomflow_fc_group_json(footprintName symName comps fallbackSymName)
	let((rep repSym repX repY repRot repMir instancesJson pinsJson geometryJson
	     instParts pinParts instFirst pinFirst retObj)
		rep = nil
		repSym = nil
		foreach(c comps
			when(!rep
				let((sym)
					sym = car(errset(c->symbol nil))
					when(sym && !car(errset(sym->isMirrored nil))
						rep = c
						repSym = sym
					)
				)
			)
		)
		unless(rep
			foreach(c comps
				when(!rep
					let((sym)
						sym = car(errset(c->symbol nil))
						when(sym
							rep = c
							repSym = sym
						)
					)
				)
			)
		)
		when(!repSym && rep
			repSym = car(errset(rep->symbol nil))
		)
		repX = 0.0
		repY = 0.0
		repRot = 0.0
		repMir = nil
		when(repSym
			let((xy)
				xy = car(errset(repSym->xy nil))
				when(boomflow_fc_point_p(xy)
					repX = boomflow_fc_to_mm(car(xy))
					repY = boomflow_fc_to_mm(cadr(xy))
				)
				repRot = boomflow_fc_to_float(car(errset(repSym->rotation nil)) 0.0)
				repMir = car(errset(repSym->isMirrored nil))
			)
		)
		instParts = '()
		foreach(c comps
			when(c
				instParts = cons(boomflow_fc_instance_json(c) instParts)
			)
		)
		instancesJson = strcat("[" buildString(reverse(instParts) ",") "]")
		pinParts = '()
		when(repSym
			foreach(p or(car(errset(repSym->pins nil)) nil)
				when(p
					pinParts = cons(boomflow_fc_pin_json(p) pinParts)
				)
			)
		)
		pinsJson = strcat("[" buildString(reverse(pinParts) ",") "]")
		geometryJson = boomflow_fc_package_geometry_json(repSym)
		when(!stringp(symName) || strlen(boomflow_fc_trim(symName)) == 0
			symName = fallbackSymName
		)
		strcat(
			"{"
			"\"footprintName\":" boomflow_fc_json_str(footprintName) ","
			"\"symbolName\":" boomflow_fc_json_str(boomflow_fc_trim(symName)) ","
			"\"representativeXMm\":" boomflow_fc_json_num(repX) ","
			"\"representativeYMm\":" boomflow_fc_json_num(repY) ","
			"\"representativeRotationDeg\":" boomflow_fc_json_num(repRot) ","
			"\"representativeMirrored\":" boomflow_fc_json_bool(repMir) ","
			"\"instances\":" instancesJson ","
			"\"pins\":" pinsJson ","
			"\"packageGeometry\":" geometryJson ","
			"\"model3d\":" boomflow_fc_model3d_json()
			"}"
		)
	)
)

; -- Main entry --------------------------------------------------------------

procedure( boomflow_FootprintCheck_ReadBoard(outPath)
	prog((dsn port components compCount symbolCount uniqueGroupCount
	      groupsTbl seenTbl nameTbl symNameTbl groupKeys groupKey
	      unitsInfo designName designPath units accuracy
	      readOnly modified verStr symbollessCount firstGroup
	      compsForGroup c sym pkg key repSymName safePath)
		unless(boomflow_fc_has_design()
			return(boomflow_fc_json_err("No Allegro board design is currently open."))
		)
		safePath = boomflow_fc_trim(boomflow_fc_as_str(outPath))
		when(safePath == ""
			return(boomflow_fc_json_err("Output path is required."))
		)
		boomflow_fc_ctx = list(boomflow_fc_mm_per_unit())
		dsn = car(errset(axlDBGetDesign() nil))
		unless(dsn
			return(boomflow_fc_json_err("No Allegro board design is currently open."))
		)
		components = or(car(errset(dsn->components nil)) nil)
		unless(listp(components) components = nil)
		compCount = length(components)
		symbolCount = length(or(car(errset(dsn->symbols nil)) nil))
		groupsTbl = makeTable("boomflowFcGroups" nil)
		seenTbl = makeTable("boomflowFcSeen" nil)
		nameTbl = makeTable("boomflowFcNames" nil)
		symNameTbl = makeTable("boomflowFcSymNames" nil)
		groupKeys = '()
		symbollessCount = 0
		foreach(c components
			when(c
				sym = car(errset(c->symbol nil))
				pkg = boomflow_fc_trim(boomflow_fc_as_str(car(errset(c->package nil))))
				when(pkg == "" && sym
					pkg = boomflow_fc_trim(boomflow_fc_as_str(car(errset(sym->name nil))))
				)
				when(pkg == ""
					pkg = "UNNAMED"
				)
				unless(sym
					symbollessCount++
				)
				key = upperCase(pkg)
				unless(seenTbl[key]
					seenTbl[key] = t
					groupKeys = cons(key groupKeys)
					nameTbl[key] = pkg
					when(sym
						let((sn)
							sn = boomflow_fc_trim(boomflow_fc_as_str(car(errset(sym->name nil))))
							when(sn != "" symNameTbl[key] = sn)
						)
					)
				)
				groupsTbl[key] = cons(c groupsTbl[key])
			)
		)
		groupKeys = reverse(groupKeys)
		uniqueGroupCount = length(groupKeys)
		designName = boomflow_fc_current_design_name()
		designPath = boomflow_fc_drawing_path()
		when(designPath == "" || !rexMatchp("\\.brd$" lowerCase(designPath))
			return(boomflow_fc_json_err("Footprint Check requires an open Allegro layout board (.brd)."))
		)
		port = outfile(safePath)
		unless(port
			return(boomflow_fc_json_err("Failed to open the Footprint Check output file."))
		)
		unitsInfo = boomflow_fc_design_units_info()
		units = nth(0 unitsInfo)
		accuracy = nth(1 unitsInfo)
		readOnly = boomflow_fc_design_read_only(dsn)
		modified = boomflow_fc_design_modified()
		verStr = sprintf(nil "%.1f" boomflow_fc_to_float(car(errset(axlVersion('version) nil)) 17.4))
		fprintf(port "{\"ok\":true,")
		fprintf(port "\"designName\":%s," boomflow_fc_json_str(designName))
		fprintf(port "\"designPath\":%s," boomflow_fc_json_str(designPath))
		fprintf(port "\"units\":%s," boomflow_fc_json_str(units))
		fprintf(port "\"accuracy\":%s," boomflow_fc_json_int(accuracy))
		fprintf(port "\"readOnly\":%s," boomflow_fc_json_bool(readOnly))
		fprintf(port "\"designModified\":%s," boomflow_fc_json_bool(modified))
		fprintf(port "\"allegroVersion\":%s," boomflow_fc_json_str(verStr))
		fprintf(port "\"componentCount\":%s," boomflow_fc_json_int(compCount))
		fprintf(port "\"symbolCount\":%s," boomflow_fc_json_int(symbolCount))
		fprintf(port "\"uniqueGroupCount\":%s," boomflow_fc_json_int(uniqueGroupCount))
		fprintf(port "\"groups\":[")
		firstGroup = t
		foreach(groupKey groupKeys
			compsForGroup = reverse(groupsTbl[groupKey])
			repSymName = symNameTbl[groupKey] || nameTbl[groupKey] || ""
			unless(firstGroup
				fprintf(port ",")
			)
			firstGroup = nil
			fprintf(port "%s" boomflow_fc_group_json(
				nameTbl[groupKey] || groupKey
				repSymName
				compsForGroup
				repSymName
			))
		)
		fprintf(port "],\"warnings\":[")
		when(symbollessCount > 0
			fprintf(port "%s" boomflow_fc_json_str(
				sprintf(nil "%d placed component(s) have no symbol definition." symbollessCount)
			))
		)
		fprintf(port "]}\n")
		close(port)
		return(strcat(
			"{\"ok\":true,\"outputPath\":"
			boomflow_fc_json_str(safePath)
			",\"componentCount\":"
			boomflow_fc_json_int(compCount)
			",\"groupCount\":"
			boomflow_fc_json_int(uniqueGroupCount)
			"}"
		))
	)
)
