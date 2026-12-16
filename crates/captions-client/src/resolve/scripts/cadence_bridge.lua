-- Cadence Bridge for DaVinci Resolve (Free & Studio)
-- Installed automatically by Cadence. Launch via Workspace -> Scripts -> Cadence Bridge.

local resolve_obj = resolve or (bmd and bmd.scriptapp and bmd.scriptapp("Resolve"))
local fu_obj = fu or fusion or (resolve_obj and resolve_obj:Fusion())
if not resolve_obj or not fu_obj then
    print("[Cadence Bridge] Run this script from inside DaVinci Resolve (Workspace -> Scripts -> Cadence Bridge).")
    return
end

local is_windows = (package.config:sub(1, 1) == "\\")
local sep = is_windows and "\\" or "/"

local function get_bridge_dir()
    local custom = os.getenv("CADENCE_RESOLVE_BRIDGE_DIR")
    if custom and custom ~= "" then
        return custom
    end
    if is_windows then
        local base = os.getenv("LOCALAPPDATA") or os.getenv("TEMP") or "C:\\Temp"
        return base .. "\\cadence\\resolve-bridge"
    else
        local home = os.getenv("HOME")
        if home and home ~= "" then
            return home .. "/.cache/cadence/resolve-bridge"
        end
        return "/tmp/cadence-resolve-bridge"
    end
end

local bridge_dir = get_bridge_dir()
if bmd and bmd.createdir then
    bmd.createdir(bridge_dir)
end

local req_path = bridge_dir .. sep .. "req.json"
local heartbeat_path = bridge_dir .. sep .. "heartbeat.txt"

-- Minimal pure-Lua JSON encoder/decoder (Lua 5.1 / LuaJIT compatible)
local ARRAY_MT = {}
local function json_array(t)
    return setmetatable(t or {}, ARRAY_MT)
end

local function json_escape(s)
    local out = tostring(s)
    out = out:gsub("\\", "\\\\")
    out = out:gsub('"', '\\"')
    out = out:gsub("\b", "\\b")
    out = out:gsub("\f", "\\f")
    out = out:gsub("\n", "\\n")
    out = out:gsub("\r", "\\r")
    out = out:gsub("\t", "\\t")
    out = out:gsub("[%z\1-\31]", function(c)
        return string.format("\\u%04x", string.byte(c))
    end)
    return '"' .. out .. '"'
end

local function json_encode(v)
    local tv = type(v)
    if v == nil then
        return "null"
    elseif tv == "boolean" then
        return v and "true" or "false"
    elseif tv == "number" then
        if v ~= v or v == math.huge or v == -math.huge then
            return "null"
        end
        return tostring(v)
    elseif tv == "string" then
        return json_escape(v)
    elseif tv == "table" then
        local is_arr = (getmetatable(v) == ARRAY_MT)
        if not is_arr then
            local n = 0
            local all_int = true
            for k, _ in pairs(v) do
                if type(k) ~= "number" or k < 1 or math.floor(k) ~= k then
                    all_int = false
                    break
                end
                if k > n then n = k end
            end
            if all_int and n > 0 then
                is_arr = true
            end
        end
        local parts = {}
        if is_arr then
            for i = 1, #v do
                parts[i] = json_encode(v[i])
            end
            return "[" .. table.concat(parts, ",") .. "]"
        else
            for k, val in pairs(v) do
                if val ~= nil then
                    parts[#parts + 1] = json_escape(tostring(k)) .. ":" .. json_encode(val)
                end
            end
            return "{" .. table.concat(parts, ",") .. "}"
        end
    end
    return "null"
end

local function json_decode(str)
    local pos = 1
    local len = #str

    local function skip_ws()
        while pos <= len do
            local b = string.byte(str, pos)
            if b == 32 or b == 9 or b == 10 or b == 13 then
                pos = pos + 1
            else
                break
            end
        end
    end

    local parse_value

    local function parse_string()
        pos = pos + 1 -- skip opening quote
        local out = {}
        while pos <= len do
            local c = string.sub(str, pos, pos)
            if c == '"' then
                pos = pos + 1
                return table.concat(out)
            elseif c == "\\" then
                pos = pos + 1
                local esc = string.sub(str, pos, pos)
                pos = pos + 1
                if esc == '"' or esc == "\\" or esc == "/" then
                    out[#out + 1] = esc
                elseif esc == "b" then
                    out[#out + 1] = "\b"
                elseif esc == "f" then
                    out[#out + 1] = "\f"
                elseif esc == "n" then
                    out[#out + 1] = "\n"
                elseif esc == "r" then
                    out[#out + 1] = "\r"
                elseif esc == "t" then
                    out[#out + 1] = "\t"
                elseif esc == "u" then
                    local hex = string.sub(str, pos, pos + 3)
                    pos = pos + 4
                    local code = tonumber(hex, 16) or 32
                    if code < 128 then
                        out[#out + 1] = string.char(code)
                    elseif code < 2048 then
                        out[#out + 1] = string.char(192 + math.floor(code / 64), 128 + (code % 64))
                    else
                        out[#out + 1] = string.char(
                            224 + math.floor(code / 4096),
                            128 + (math.floor(code / 64) % 64),
                            128 + (code % 64)
                        )
                    end
                end
            else
                out[#out + 1] = c
                pos = pos + 1
            end
        end
        return table.concat(out)
    end

    local function parse_number()
        local start_p = pos
        local _, end_p = string.find(str, "^-?%d+%.?%d*[eE]?[+-]?%d*", pos)
        if not end_p then
            error("invalid number at " .. tostring(pos))
        end
        pos = end_p + 1
        return tonumber(string.sub(str, start_p, end_p))
    end

    local function parse_array()
        pos = pos + 1 -- skip '['
        local arr = {}
        skip_ws()
        if string.sub(str, pos, pos) == "]" then
            pos = pos + 1
            return arr
        end
        while pos <= len do
            skip_ws()
            arr[#arr + 1] = parse_value()
            skip_ws()
            local c = string.sub(str, pos, pos)
            if c == "]" then
                pos = pos + 1
                return arr
            elseif c == "," then
                pos = pos + 1
            else
                error("expected ',' or ']' at " .. tostring(pos))
            end
        end
        return arr
    end

    local function parse_object()
        pos = pos + 1 -- skip '{'
        local obj = {}
        skip_ws()
        if string.sub(str, pos, pos) == "}" then
            pos = pos + 1
            return obj
        end
        while pos <= len do
            skip_ws()
            local k = parse_string()
            skip_ws()
            if string.sub(str, pos, pos) ~= ":" then
                error("expected ':' at " .. tostring(pos))
            end
            pos = pos + 1
            skip_ws()
            obj[k] = parse_value()
            skip_ws()
            local c = string.sub(str, pos, pos)
            if c == "}" then
                pos = pos + 1
                return obj
            elseif c == "," then
                pos = pos + 1
            else
                error("expected ',' or '}' at " .. tostring(pos))
            end
        end
        return obj
    end

    parse_value = function()
        skip_ws()
        local c = string.sub(str, pos, pos)
        if c == '"' then
            return parse_string()
        elseif c == "{" then
            return parse_object()
        elseif c == "[" then
            return parse_array()
        elseif string.sub(str, pos, pos + 3) == "true" then
            pos = pos + 4
            return true
        elseif string.sub(str, pos, pos + 4) == "false" then
            pos = pos + 5
            return false
        elseif string.sub(str, pos, pos + 3) == "null" then
            pos = pos + 4
            return nil
        else
            return parse_number()
        end
    end

    return parse_value()
end

-- Resolve helpers
local function parse_fps(raw)
    if raw == nil then return 30.0 end
    local s = tostring(raw):match("^%s*(%S+)")
    local v = tonumber(s)
    if v and v > 0 then return v end
    return 30.0
end

local function tc_to_frames(tc, fps)
    if not tc then return 0 end
    local s = tostring(tc):gsub(";", ":")
    local hh, mm, ss, ff = s:match("(%d+):(%d+):(%d+):(%d+)")
    if not hh then return 0 end
    local nom = math.max(1, math.floor(fps + 0.5))
    return ((tonumber(hh) * 3600 + tonumber(mm) * 60 + tonumber(ss)) * nom) + tonumber(ff)
end

local function frames_to_tc(total_frames, fps)
    local nom = math.max(1, math.floor(fps + 0.5))
    local f = math.max(0, math.floor(total_frames + 0.5))
    local ff = f % nom
    local sec = math.floor(f / nom)
    local ss = sec % 60
    local mins = math.floor(sec / 60)
    local mm = mins % 60
    local hh = math.floor(mins / 60)
    return string.format("%02d:%02d:%02d:%02d", hh, mm, ss, ff)
end

local function basename(p)
    return tostring(p):match("([^/\\]+)$") or tostring(p)
end

local function find_or_create_cadence_folder(mp)
    local root = mp:GetRootFolder()
    if not root then return nil end
    local subs = root:GetSubFolderList() or {}
    for _, sub in ipairs(subs) do
        local ok, name = pcall(function() return sub:GetName() end)
        if ok and name == "Cadence" then
            return sub
        end
    end
    local created = mp:AddSubFolder(root, "Cadence")
    return created or root
end

local function find_media_item_by_uid(folder, uid, preferred_folder)
    if preferred_folder and uid then
        local pclips = preferred_folder:GetClipList() or {}
        for _, clip in ipairs(pclips) do
            local ok, cid = pcall(function() return clip:GetUniqueId() end)
            if ok and cid == uid then
                return clip
            end
        end
    end
    if not folder or not uid then return nil end
    local clips = folder:GetClipList() or {}
    for _, clip in ipairs(clips) do
        local ok, cid = pcall(function() return clip:GetUniqueId() end)
        if ok and cid == uid then
            return clip
        end
    end
    local subs = folder:GetSubFolderList() or {}
    for _, sub in ipairs(subs) do
        if sub ~= preferred_folder then
            local found = find_media_item_by_uid(sub, uid)
            if found then return found end
        end
    end
    return nil
end

local function handle_request(req)
    local cmd = req.cmd or ""
    local params = req.params or {}
    local pm = resolve_obj:GetProjectManager()
    local project = pm and pm:GetCurrentProject() or nil

    if cmd == "ping" then
        local ok_v, version = pcall(function() return resolve_obj:GetVersionString() end)
        local ok_p, product = pcall(function() return resolve_obj:GetProductName() end)
        local tl = project and project:GetCurrentTimeline() or nil
        return {
            ok = true,
            result = {
                version = ok_v and version or nil,
                product = ok_p and product or "DaVinci Resolve",
                project_name = project and project:GetName() or nil,
                timeline_name = tl and tl:GetName() or nil,
                bridge = "lua",
            },
        }
    end

    if not project then
        return { ok = false, error = "No project open in DaVinci Resolve.", code = "no_project" }
    end

    local timeline = project:GetCurrentTimeline()
    if not timeline then
        return { ok = false, error = "No active timeline in DaVinci Resolve.", code = "no_timeline" }
    end

    local function setting_truthy(val)
        if val == true or val == 1 then return true end
        local s = tostring(val or ""):lower():gsub("^%s*(.-)%s*$", "%1")
        return s == "1" or s == "true" or s == "yes" or s == "vertical" or s == "portrait"
    end

    local function active_setting(key)
        local use_custom = setting_truthy(timeline:GetSetting("useCustomSettings"))
        if use_custom then
            local tv = timeline:GetSetting(key)
            if tv ~= nil and tostring(tv) ~= "" then return tv end
            return project:GetSetting(key)
        else
            local pv = project:GetSetting(key)
            if pv ~= nil and tostring(pv) ~= "" then return pv end
            return timeline:GetSetting(key)
        end
    end

    local fps = parse_fps(active_setting("timelineFrameRate"))
    local width = math.floor(tonumber(active_setting("timelineResolutionWidth") or 1920) or 1920)
    local height = math.floor(tonumber(active_setting("timelineResolutionHeight") or 1080) or 1080)
    local vertical = setting_truthy(active_setting("useVerticalResolution")) or setting_truthy(active_setting("timelineUseVerticalResolution"))
    if vertical and width > height then
        width, height = height, width
    end
    local start_frame = math.floor(tonumber(timeline:GetStartFrame() or 0) or 0)

    if cmd == "inspect" then
        local cur_tc = timeline:GetCurrentTimecode() or ""
        local cur_frame = tc_to_frames(cur_tc, fps)
        local playhead = math.max(0.0, (cur_frame - start_frame) / fps)

        local video_tracks = json_array({})
        local v_count = math.floor(tonumber(timeline:GetTrackCount("video") or 0) or 0)
        for idx = 1, v_count do
            local name = timeline:GetTrackName("video", idx) or ("V" .. tostring(idx))
            local items = timeline:GetItemListInTrack("video", idx) or {}
            video_tracks[#video_tracks + 1] = {
                id = idx,
                name = name,
                clips = #items,
            }
        end

        local audio_tracks = json_array({})
        local a_count = math.floor(tonumber(timeline:GetTrackCount("audio") or 0) or 0)
        for idx = 1, a_count do
            local name = timeline:GetTrackName("audio", idx) or ("A" .. tostring(idx))
            local items = timeline:GetItemListInTrack("audio", idx) or {}
            local clips = json_array({})
            for _, it in ipairs(items) do
                pcall(function()
                    local mpi = it:GetMediaPoolItem()
                    if not mpi then return end
                    local file_path = mpi:GetClipProperty("File Path") or ""
                    if file_path == "" then return end
                    local clip_start = tonumber(it:GetStart() or start_frame) or start_frame
                    local clip_end = tonumber(it:GetEnd() or clip_start) or clip_start
                    local left_off = tonumber(it:GetLeftOffset() or 0) or 0
                    clips[#clips + 1] = {
                        name = it:GetName() or basename(file_path),
                        path = file_path,
                        timeline_start = math.max(0.0, (clip_start - start_frame) / fps),
                        source_in = math.max(0.0, left_off / fps),
                        duration = math.max(0.0, (clip_end - clip_start) / fps),
                    }
                end)
            end
            audio_tracks[#audio_tracks + 1] = {
                id = idx,
                name = name,
                clips = clips,
            }
        end

        local ok_u, tl_uid = pcall(function() return timeline:GetUniqueId() end)
        if not ok_u or not tl_uid then
            tl_uid = timeline:GetName()
        end

        return {
            ok = true,
            result = {
                width = width,
                height = height,
                fps = fps,
                start_frame = start_frame,
                playhead = playhead,
                tracks = video_tracks,
                audio_tracks = audio_tracks,
                project_name = project:GetName(),
                timeline_id = tl_uid,
                timeline_name = timeline:GetName(),
            },
        }
    end

    if cmd == "add_track" then
        local ok = timeline:AddTrack("video")
        if not ok then
            return { ok = false, error = "DaVinci Resolve refused to create a new video track." }
        end
        local new_count = math.floor(tonumber(timeline:GetTrackCount("video") or 1) or 1)
        return { ok = true, result = { track = new_count } }
    end

    if cmd == "import" then
        local path = params.path or ""
        if path == "" then
            return { ok = false, error = "path is required for import" }
        end
        local mp = project:GetMediaPool()
        local folder = find_or_create_cadence_folder(mp)
        if folder then
            mp:SetCurrentFolder(folder)
        end
        local imported = mp:ImportMedia({ path }) or {}
        if #imported == 0 then
            return { ok = false, error = "Resolve failed to import media: " .. path }
        end
        local mpi = imported[1]
        local ok_u, uid = pcall(function() return mpi:GetUniqueId() end)
        if not ok_u or not uid then uid = path end
        return { ok = true, result = { item = uid, path = path } }
    end

    if cmd == "place" then
        local item_uid = params.item
        local track_idx = math.floor(tonumber(params.track or 1) or 1)
        local start_sec = tonumber(params.start or 0.0) or 0.0
        local mp = project:GetMediaPool()
        local cadence_folder = find_or_create_cadence_folder(mp)
        local mpi = find_media_item_by_uid(mp:GetRootFolder(), item_uid, cadence_folder)
        if not mpi and type(item_uid) == "string" then
            local f = io.open(item_uid, "r")
            if f then
                f:close()
                local folder = find_or_create_cadence_folder(mp)
                if folder then mp:SetCurrentFolder(folder) end
                local imported = mp:ImportMedia({ item_uid }) or {}
                mpi = imported[1]
            end
        end
        if not mpi then
            return { ok = false, error = "MediaPoolItem not found in Resolve: " .. tostring(item_uid) }
        end

        local v_count = math.floor(tonumber(timeline:GetTrackCount("video") or 0) or 0)
        while v_count < track_idx do
            if not timeline:AddTrack("video") then break end
            v_count = v_count + 1
        end

        local record_frame = start_frame + math.floor(math.max(0.0, start_sec) * fps + 0.5)
        local clip_info = {
            mediaPoolItem = mpi,
            mediaType = 1,
            trackIndex = track_idx,
            recordFrame = record_frame,
        }
        local placed = mp:AppendToTimeline({ clip_info }) or {}
        if #placed == 0 then
            return { ok = false, error = "AppendToTimeline did not insert the clip into the Resolve timeline." }
        end
        local tl_item = placed[1]
        local ok_u, clip_uid = pcall(function() return tl_item:GetUniqueId() end)
        if not ok_u or not clip_uid then
            clip_uid = tostring(track_idx) .. ":" .. tostring(record_frame)
        end
        return {
            ok = true,
            result = {
                clip = clip_uid,
                track = track_idx,
                record_frame = record_frame,
                start = math.max(0.0, (record_frame - start_frame) / fps),
            },
        }
    end

    if cmd == "delete" then
        local clip_uid = params.clip
        local v_count = math.floor(tonumber(timeline:GetTrackCount("video") or 0) or 0)
        local target = nil
        for idx = 1, v_count do
            local items = timeline:GetItemListInTrack("video", idx) or {}
            for _, it in ipairs(items) do
                local ok_u, uid = pcall(function() return it:GetUniqueId() end)
                if ok_u and uid == clip_uid then
                    target = it
                    break
                end
            end
            if target then break end
        end
        if not target then
            return { ok = false, error = "Clip not found in Resolve timeline: " .. tostring(clip_uid), code = "not_found" }
        end
        local ok = timeline:DeleteClips({ target }, false)
        if not ok then
            return { ok = false, error = "Resolve failed to remove the old clip." }
        end
        return { ok = true, result = { deleted = clip_uid } }
    end

    if cmd == "batch_sync" then
        local clips = params.clips or {}
        if #clips == 0 then
            return { ok = true, result = { results = json_array({}) } }
        end
        local mp = project:GetMediaPool()
        local folder = find_or_create_cadence_folder(mp)
        if folder then
            mp:SetCurrentFolder(folder)
        end

        -- 1. Batch-delete all replaced clips in a single timeline scan.
        local old_uids = {}
        local has_old = false
        for _, entry in ipairs(clips) do
            if entry.old_clip ~= nil then
                old_uids[tostring(entry.old_clip)] = true
                has_old = true
            end
        end
        if has_old then
            local to_delete = {}
            local v_count = math.floor(tonumber(timeline:GetTrackCount("video") or 0) or 0)
            for idx = 1, v_count do
                local items = timeline:GetItemListInTrack("video", idx) or {}
                for _, it in ipairs(items) do
                    local ok_u, uid = pcall(function() return it:GetUniqueId() end)
                    if ok_u and uid and old_uids[tostring(uid)] then
                        to_delete[#to_delete + 1] = it
                    end
                end
            end
            if #to_delete > 0 then
                pcall(function() timeline:DeleteClips(to_delete, false) end)
            end
        end

        -- 2. Batch-import all unique rendered paths in a single ImportMedia call.
        local unique_paths = {}
        local seen_paths = {}
        for _, entry in ipairs(clips) do
            local p = entry.path or ""
            if p ~= "" and not seen_paths[p] then
                seen_paths[p] = true
                unique_paths[#unique_paths + 1] = p
            end
        end
        local path_to_mpi = {}
        if #unique_paths > 0 then
            local imported = mp:ImportMedia(unique_paths) or {}
            for _, mpi in ipairs(imported) do
                pcall(function()
                    local fp = mpi:GetClipProperty("File Path") or ""
                    if fp ~= "" then
                        path_to_mpi[fp] = mpi
                        path_to_mpi[basename(fp)] = mpi
                    end
                end)
            end
            if #imported == #unique_paths then
                for i = 1, #unique_paths do
                    if not path_to_mpi[unique_paths[i]] then
                        path_to_mpi[unique_paths[i]] = imported[i]
                    end
                end
            end
            for _, p in ipairs(unique_paths) do
                if not path_to_mpi[p] and not path_to_mpi[basename(p)] then
                    local single = mp:ImportMedia({ p }) or {}
                    if single[1] then
                        path_to_mpi[p] = single[1]
                    end
                end
            end
        end

        -- 3. Ensure destination video tracks exist.
        local max_track = 1
        for _, entry in ipairs(clips) do
            local t = math.floor(tonumber(entry.track or 1) or 1)
            if t > max_track then max_track = t end
        end
        local v_count = math.floor(tonumber(timeline:GetTrackCount("video") or 0) or 0)
        while v_count < max_track do
            if not timeline:AddTrack("video") then break end
            v_count = v_count + 1
        end

        -- 4. Batch-append all clips onto the timeline in a single AppendToTimeline call.
        local clip_infos = {}
        local meta = {}
        for i, entry in ipairs(clips) do
            local p = entry.path or ""
            local mpi = path_to_mpi[p] or path_to_mpi[basename(p)]
            if not mpi then
                return { ok = false, error = "Resolve failed to import media: " .. tostring(p) }
            end
            local track_idx = math.floor(tonumber(entry.track or 1) or 1)
            local start_sec = tonumber(entry.start or 0.0) or 0.0
            local record_frame = start_frame + math.floor(math.max(0.0, start_sec) * fps + 0.5)
            clip_infos[i] = {
                mediaPoolItem = mpi,
                mediaType = 1,
                trackIndex = track_idx,
                recordFrame = record_frame,
            }
            local ok_u, item_uid = pcall(function() return mpi:GetUniqueId() end)
            if not ok_u or not item_uid then item_uid = p end
            meta[i] = { item_uid = item_uid, track_idx = track_idx, record_frame = record_frame }
        end

        local placed = mp:AppendToTimeline(clip_infos) or {}
        if #placed ~= #clip_infos then
            placed = {}
            for i, info in ipairs(clip_infos) do
                local one = mp:AppendToTimeline({ info }) or {}
                if #one == 0 then
                    return { ok = false, error = "AppendToTimeline did not insert the clip into the Resolve timeline." }
                end
                placed[i] = one[1]
            end
        end

        local results = json_array({})
        for i = 1, #placed do
            local tl_item = placed[i]
            local m = meta[i]
            local ok_u, clip_uid = pcall(function() return tl_item:GetUniqueId() end)
            if not ok_u or not clip_uid then
                clip_uid = tostring(m.track_idx) .. ":" .. tostring(m.record_frame)
            end
            results[i] = {
                item = m.item_uid,
                clip = clip_uid,
                track = m.track_idx,
                record_frame = m.record_frame,
                start = math.max(0.0, (m.record_frame - start_frame) / fps),
            }
        end
        return { ok = true, result = { results = results } }
    end

    if cmd == "set_playhead" then
        local sec = math.max(0.0, tonumber(params.seconds or 0.0) or 0.0)
        local target_frame = start_frame + math.floor(sec * fps + 0.5)
        local tc = frames_to_tc(target_frame, fps)
        local ok = timeline:SetCurrentTimecode(tc)
        if not ok then
            return { ok = false, error = "Resolve refused to move playhead to " .. tc }
        end
        return { ok = true, result = { timecode = tc } }
    end

    return { ok = false, error = "unknown command: " .. tostring(cmd) }
end

local function write_file_atomic(target_path, content)
    local tmp = target_path .. ".tmp"
    local f = io.open(tmp, "wb")
    if not f then return false end
    f:write(content)
    f:close()
    os.remove(target_path)
    os.rename(tmp, target_path)
    return true
end

local function write_heartbeat()
    local f = io.open(heartbeat_path, "wb")
    if f then
        f:write(tostring(os.time()))
        f:close()
    end
end

-- Compact non-blocking UI window
local ui = fu_obj.UIManager
local disp = bmd.UIDispatcher(ui)

local win = disp:AddWindow({
    ID = "CadenceBridgeWin",
    WindowTitle = "Cadence Bridge",
    Geometry = { 120, 120, 320, 110 },
    Spacing = 8,
    Margin = 14,
    ui:VGroup{
        ID = "root",
        ui:Label{
            ID = "StatusLabel",
            Text = "Bridge active — waiting for Cadence…",
            Alignment = { AlignHCenter = true, AlignVCenter = true },
        },
        ui:HGroup{
            Weight = 0,
            ui:HGap(0, 1),
            ui:Button{ ID = "CloseBtn", Text = "Close Bridge" },
            ui:HGap(0, 1),
        },
    },
})

local itm = win:GetItems()
local last_hb = 0
local handled_count = 0

local timer = ui:Timer{
    ID = "CadencePollTimer",
    Interval = 25,
    SingleShot = false,
}

write_heartbeat()
last_hb = os.time()

function disp.On.Timeout(ev)
    if ev.who ~= timer.ID then return end
    local now = os.time()
    if now - last_hb >= 2 then
        write_heartbeat()
        last_hb = now
    end

    local f = io.open(req_path, "rb")
    if not f then return end
    local raw = f:read("*a")
    f:close()
    os.remove(req_path)

    if not raw or raw == "" then return end

    local ok_dec, req = pcall(json_decode, raw)
    if not ok_dec or type(req) ~= "table" then
        return
    end
    local req_id = tostring(req.id or "0")
    local ok_run, reply = pcall(handle_request, req)
    if not ok_run then
        reply = { ok = false, error = "internal error in Lua bridge: " .. tostring(reply) }
    end

    local res_path = bridge_dir .. sep .. "res_" .. req_id .. ".json"
    write_file_atomic(res_path, json_encode(reply))

    handled_count = handled_count + 1
    if itm and itm.StatusLabel then
        itm.StatusLabel.Text = "Connected to Cadence (" .. tostring(handled_count) .. " cmds)"
    end
end

local function shutdown()
    timer:Stop()
    os.remove(heartbeat_path)
    disp:ExitLoop()
end

function win.On.CloseBtn.Clicked(ev)
    shutdown()
end

function win.On.CadenceBridgeWin.Close(ev)
    shutdown()
end

win:Show()
timer:Start()
disp:RunLoop()
win:Hide()
