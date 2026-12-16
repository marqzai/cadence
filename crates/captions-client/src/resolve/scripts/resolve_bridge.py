
import json
import math
import os
import sys

def respond(ok, result=None, error=None, code=None):
    payload = {"ok": ok}
    if ok:
        payload["result"] = result
    else:
        payload["error"] = str(error or "unknown error")
        if code:
            payload["code"] = code
    sys.stdout.write(json.dumps(payload, ensure_ascii=False) + "\n")
    sys.stdout.flush()

def parse_fps(raw):
    if raw is None:
        return 30.0
    s = str(raw).strip()
    if not s:
        return 30.0
    # Strip trailing "DF" or spaces (e.g. "29.97 DF")
    parts = s.split()
    try:
        v = float(parts[0])
        return v if v > 0 else 30.0
    except Exception:
        return 30.0

def tc_to_frames(tc, fps):
    if not tc:
        return 0
    s = str(tc).strip().replace(";", ":")
    parts = s.split(":")
    if len(parts) != 4:
        return 0
    try:
        hh, mm, ss, ff = [int(p) for p in parts]
    except Exception:
        return 0
    nom = int(round(fps))
    return ((hh * 3600 + mm * 60 + ss) * nom) + ff

def frames_to_tc(total_frames, fps):
    nom = max(1, int(round(fps)))
    f = max(0, int(round(total_frames)))
    ff = f % nom
    sec = f // nom
    ss = sec % 60
    mins = sec // 60
    mm = mins % 60
    hh = mins // 60
    return f"{hh:02d}:{mm:02d}:{ss:02d}:{ff:02d}"

def connect_resolve():
    try:
        import DaVinciResolveScript as dvr
    except Exception as e:
        respond(False, error=f"DaVinciResolveScript unavailable: {e}", code="no_module")
        sys.exit(0)
    try:
        resolve = dvr.scriptapp("Resolve")
    except Exception as e:
        respond(False, error=f"Failed to connect to DaVinci Resolve: {e}", code="connect_failed")
        sys.exit(0)
    if resolve is None:
        respond(
            False,
            error=(
                "Could not connect to DaVinci Resolve. In Resolve Free, open "
                "Workspace > Scripts > Cadence Bridge inside Resolve. In Resolve Studio, "
                "enable 'External scripting using: Local' in Preferences > System > General."
            ),
            code="not_connected",
        )
        sys.exit(0)
    return resolve

def find_or_create_cadence_folder(media_pool):
    root = media_pool.GetRootFolder()
    if root is None:
        return None
    for sub in (root.GetSubFolderList() or []):
        try:
            if sub.GetName() == "Cadence":
                return sub
        except Exception:
            pass
    created = media_pool.AddSubFolder(root, "Cadence")
    return created if created is not None else root

def find_media_item_by_uid(folder, uid, preferred_folder=None):
    if preferred_folder is not None:
        for clip in (preferred_folder.GetClipList() or []):
            try:
                if clip.GetUniqueId() == uid:
                    return clip
            except Exception:
                pass
    if folder is None:
        return None
    for clip in (folder.GetClipList() or []):
        try:
            if clip.GetUniqueId() == uid:
                return clip
        except Exception:
            pass
    for sub in (folder.GetSubFolderList() or []):
        if preferred_folder is not None and sub == preferred_folder:
            continue
        found = find_media_item_by_uid(sub, uid)
        if found is not None:
            return found
    return None

def main():
    raw_in = sys.stdin.read().strip()
    if not raw_in:
        respond(False, error="empty request")
        return
    try:
        req = json.loads(raw_in)
    except Exception as e:
        respond(False, error=f"invalid json request: {e}")
        return

    cmd = req.get("cmd", "")
    params = req.get("params") or {}

    resolve = connect_resolve()
    pm = resolve.GetProjectManager()
    project = pm.GetCurrentProject() if pm else None

    if cmd == "ping":
        version = None
        product = None
        try:
            version = resolve.GetVersionString()
        except Exception:
            pass
        try:
            product = resolve.GetProductName()
        except Exception:
            pass
        tl = project.GetCurrentTimeline() if project else None
        respond(True, {
            "version": version,
            "product": product,
            "project_name": project.GetName() if project else None,
            "timeline_name": tl.GetName() if tl else None,
        })
        return

    if project is None:
        respond(False, error="No project open in DaVinci Resolve.", code="no_project")
        return

    timeline = project.GetCurrentTimeline()
    if timeline is None:
        respond(False, error="No active timeline in DaVinci Resolve.", code="no_timeline")
        return

    def setting_truthy(val):
        return str(val or "").strip().lower() in ("1", "true", "yes", "vertical", "portrait")

    def active_setting(key):
        use_custom = setting_truthy(timeline.GetSetting("useCustomSettings"))
        if use_custom:
            return timeline.GetSetting(key) or project.GetSetting(key)
        return project.GetSetting(key) or timeline.GetSetting(key)

    fps = parse_fps(active_setting("timelineFrameRate"))
    width = int(float(active_setting("timelineResolutionWidth") or 1920))
    height = int(float(active_setting("timelineResolutionHeight") or 1080))
    vertical = setting_truthy(active_setting("useVerticalResolution")) or setting_truthy(active_setting("timelineUseVerticalResolution"))
    if vertical and width > height:
        width, height = height, width
    start_frame = int(timeline.GetStartFrame() or 0)

    if cmd == "inspect":
        cur_tc = timeline.GetCurrentTimecode() or ""
        cur_frame = tc_to_frames(cur_tc, fps)
        playhead = max(0.0, (cur_frame - start_frame) / fps)

        video_tracks = []
        v_count = int(timeline.GetTrackCount("video") or 0)
        for idx in range(1, v_count + 1):
            name = timeline.GetTrackName("video", idx) or f"V{idx}"
            items = timeline.GetItemListInTrack("video", idx) or []
            video_tracks.append({
                "id": idx,
                "name": name,
                "clips": len(items),
            })

        audio_tracks = []
        a_count = int(timeline.GetTrackCount("audio") or 0)
        for idx in range(1, a_count + 1):
            name = timeline.GetTrackName("audio", idx) or f"A{idx}"
            items = timeline.GetItemListInTrack("audio", idx) or []
            clips = []
            for it in items:
                try:
                    mpi = it.GetMediaPoolItem()
                    if mpi is None:
                        continue
                    file_path = mpi.GetClipProperty("File Path") or ""
                    if not file_path:
                        continue
                    clip_start = float(it.GetStart() or start_frame)
                    clip_end = float(it.GetEnd() or clip_start)
                    left_off = float(it.GetLeftOffset() or 0.0)
                    timeline_start = max(0.0, (clip_start - start_frame) / fps)
                    duration = max(0.0, (clip_end - clip_start) / fps)
                    source_in = max(0.0, left_off / fps)
                    clips.append({
                        "name": it.GetName() or os.path.basename(file_path),
                        "path": file_path,
                        "timeline_start": timeline_start,
                        "source_in": source_in,
                        "duration": duration,
                    })
                except Exception:
                    continue
            audio_tracks.append({
                "id": idx,
                "name": name,
                "clips": clips,
            })

        tl_uid = None
        try:
            tl_uid = timeline.GetUniqueId()
        except Exception:
            tl_uid = timeline.GetName()

        respond(True, {
            "width": width,
            "height": height,
            "fps": fps,
            "start_frame": start_frame,
            "playhead": playhead,
            "tracks": video_tracks,
            "audio_tracks": audio_tracks,
            "project_name": project.GetName(),
            "timeline_id": tl_uid,
            "timeline_name": timeline.GetName(),
        })
        return

    if cmd == "add_track":
        ok = timeline.AddTrack("video")
        if not ok:
            respond(False, error="DaVinci Resolve refused to create a new video track.")
            return
        new_count = int(timeline.GetTrackCount("video") or 1)
        respond(True, {"track": new_count})
        return

    if cmd == "import":
        path = params.get("path", "")
        if not path:
            respond(False, error="path is required for import")
            return
        mp = project.GetMediaPool()
        folder = find_or_create_cadence_folder(mp)
        if folder is not None:
            mp.SetCurrentFolder(folder)
        imported = mp.ImportMedia([path]) or []
        if not imported:
            respond(False, error=f"Resolve failed to import media: {path}")
            return
        mpi = imported[0]
        uid = None
        try:
            uid = mpi.GetUniqueId()
        except Exception:
            uid = path
        respond(True, {"item": uid, "path": path})
        return

    if cmd == "place":
        item_uid = params.get("item")
        track_idx = int(params.get("track") or 1)
        start_sec = float(params.get("start") or 0.0)
        mp = project.GetMediaPool()
        cadence_folder = find_or_create_cadence_folder(mp)
        mpi = find_media_item_by_uid(mp.GetRootFolder(), item_uid, cadence_folder)
        if mpi is None and isinstance(item_uid, str) and os.path.exists(item_uid):
            folder = find_or_create_cadence_folder(mp)
            if folder is not None:
                mp.SetCurrentFolder(folder)
            imported = mp.ImportMedia([item_uid]) or []
            mpi = imported[0] if imported else None
        if mpi is None:
            respond(False, error=f"MediaPoolItem not found in Resolve: {item_uid}")
            return

        # Ensure destination video track exists
        v_count = int(timeline.GetTrackCount("video") or 0)
        while v_count < track_idx:
            if not timeline.AddTrack("video"):
                break
            v_count += 1

        record_frame = start_frame + int(round(max(0.0, start_sec) * fps))
        clip_info = {
            "mediaPoolItem": mpi,
            "mediaType": 1,
            "trackIndex": track_idx,
            "recordFrame": record_frame,
        }
        placed = mp.AppendToTimeline([clip_info]) or []
        if not placed:
            respond(False, error="AppendToTimeline did not insert the clip into the Resolve timeline.")
            return
        tl_item = placed[0]
        clip_uid = None
        try:
            clip_uid = tl_item.GetUniqueId()
        except Exception:
            clip_uid = f"{track_idx}:{record_frame}"
        respond(True, {
            "clip": clip_uid,
            "track": track_idx,
            "record_frame": record_frame,
            "start": max(0.0, (record_frame - start_frame) / fps),
        })
        return

    if cmd == "delete":
        clip_uid = params.get("clip")
        v_count = int(timeline.GetTrackCount("video") or 0)
        target = None
        for idx in range(1, v_count + 1):
            for it in (timeline.GetItemListInTrack("video", idx) or []):
                try:
                    if it.GetUniqueId() == clip_uid:
                        target = it
                        break
                except Exception:
                    pass
            if target is not None:
                break
        if target is None:
            respond(False, error=f"Clip not found in Resolve timeline: {clip_uid}", code="not_found")
            return
        ok = timeline.DeleteClips([target], False)
        if not ok:
            respond(False, error="Resolve failed to remove the old clip.")
            return
        respond(True, {"deleted": clip_uid})
        return

    if cmd == "batch_sync":
        clips = params.get("clips") or []
        if not clips:
            respond(True, {"results": []})
            return
        mp = project.GetMediaPool()
        folder = find_or_create_cadence_folder(mp)
        if folder is not None:
            mp.SetCurrentFolder(folder)

        # 1. Batch-delete all replaced clips in a single timeline scan.
        old_uids = set()
        for entry in clips:
            old_uid = entry.get("old_clip")
            if old_uid is not None:
                old_uids.add(old_uid)
        if old_uids:
            to_delete = []
            v_count = int(timeline.GetTrackCount("video") or 0)
            for idx in range(1, v_count + 1):
                for it in (timeline.GetItemListInTrack("video", idx) or []):
                    try:
                        if it.GetUniqueId() in old_uids:
                            to_delete.append(it)
                    except Exception:
                        pass
            if to_delete:
                try:
                    timeline.DeleteClips(to_delete, False)
                except Exception:
                    pass

        # 2. Batch-import all unique rendered paths in a single ImportMedia call.
        unique_paths = []
        seen_paths = set()
        for entry in clips:
            p = entry.get("path") or ""
            if p and p not in seen_paths:
                seen_paths.add(p)
                unique_paths.append(p)
        path_to_mpi = {}
        if unique_paths:
            imported = mp.ImportMedia(unique_paths) or []
            for mpi in imported:
                try:
                    fp = mpi.GetClipProperty("File Path") or ""
                    if fp:
                        path_to_mpi[os.path.normpath(fp)] = mpi
                        path_to_mpi[os.path.basename(fp)] = mpi
                except Exception:
                    pass
            if len(imported) == len(unique_paths):
                for p, mpi in zip(unique_paths, imported):
                    path_to_mpi.setdefault(os.path.normpath(p), mpi)
            for p in unique_paths:
                norm_p = os.path.normpath(p)
                if norm_p not in path_to_mpi and os.path.basename(p) not in path_to_mpi:
                    single = mp.ImportMedia([p]) or []
                    if single:
                        path_to_mpi[norm_p] = single[0]

        # 3. Ensure destination video tracks exist.
        max_track = max(int(entry.get("track") or 1) for entry in clips)
        v_count = int(timeline.GetTrackCount("video") or 0)
        while v_count < max_track:
            if not timeline.AddTrack("video"):
                break
            v_count += 1

        # 4. Batch-append all clips onto the timeline in a single AppendToTimeline call.
        clip_infos = []
        meta = []
        for entry in clips:
            p = entry.get("path") or ""
            mpi = path_to_mpi.get(os.path.normpath(p)) or path_to_mpi.get(os.path.basename(p))
            if mpi is None:
                respond(False, error=f"Resolve failed to import media: {p}")
                return
            track_idx = int(entry.get("track") or 1)
            start_sec = float(entry.get("start") or 0.0)
            record_frame = start_frame + int(round(max(0.0, start_sec) * fps))
            clip_infos.append({
                "mediaPoolItem": mpi,
                "mediaType": 1,
                "trackIndex": track_idx,
                "recordFrame": record_frame,
            })
            try:
                item_uid = mpi.GetUniqueId() or p
            except Exception:
                item_uid = p
            meta.append((item_uid, track_idx, record_frame))

        placed = mp.AppendToTimeline(clip_infos) or []
        if len(placed) != len(clip_infos):
            # Fallback to per-clip placement if Resolve rejected the batch call.
            placed = []
            for info in clip_infos:
                one = mp.AppendToTimeline([info]) or []
                if not one:
                    respond(False, error="AppendToTimeline did not insert the clip into the Resolve timeline.")
                    return
                placed.append(one[0])

        results = []
        for tl_item, (item_uid, track_idx, record_frame) in zip(placed, meta):
            try:
                clip_uid = tl_item.GetUniqueId()
            except Exception:
                clip_uid = f"{track_idx}:{record_frame}"
            results.append({
                "item": item_uid,
                "clip": clip_uid,
                "track": track_idx,
                "record_frame": record_frame,
                "start": max(0.0, (record_frame - start_frame) / fps),
            })
        respond(True, {"results": results})
        return

    if cmd == "set_playhead":
        sec = max(0.0, float(params.get("seconds") or 0.0))
        target_frame = start_frame + int(round(sec * fps))
        tc = frames_to_tc(target_frame, fps)
        ok = timeline.SetCurrentTimecode(tc)
        if not ok:
            respond(False, error=f"Resolve refused to move playhead to {tc}")
            return
        respond(True, {"timecode": tc})
        return

    respond(False, error=f"unknown command: {cmd}")

if __name__ == "__main__":
    main()
