"""Semantic planning and integrity checks for isolated SolidCraft revisions.

A semantic key names a BikeCraft body slot; SolidCraft exposes producer feature
IDs, not a persistent body UUID. Entity IDs are recorded separately.
"""
import copy
import hashlib
import json
from pathlib import Path


class CadUpdateError(ValueError):
    """A source or edit cannot be proven safe; no rebuild is substituted."""


def _sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _digest(value):
    return hashlib.sha256(json.dumps(value,sort_keys=True,separators=(',',':'),allow_nan=False).encode()).hexdigest()


def plan_index(plan):
    """Index compiler commands by named sketch and body producer."""
    sketches={}; bodies={}; parameters={}
    commands=plan['commands']; i=0
    while i<len(commands):
        command=commands[i]; kind=command['command']; params=command['params']
        if kind=='parameters.add': parameters[params['name']]=params['expression']
        if kind=='sketch.create':
            name=params['name']; chunk=[copy.deepcopy(command)]; i+=1
            while i<len(commands):
                step=copy.deepcopy(commands[i]);chunk.append(step)
                if step['command']=='sketch.finish': break
                i+=1
            if i>=len(commands): raise CadUpdateError(f'Unterminated sketch {name}')
            if name in sketches: raise CadUpdateError(f'Duplicate sketch {name}')
            sketches[name]=chunk
        elif kind.startswith('solid.') and 'body_name' in params:
            body=params['body_name']; name=params['name']
            if body in bodies: raise CadUpdateError(f'Duplicate body {body}')
            if kind in ('solid.revolve','solid.extrude'): refs=[params['sketch']]
            elif kind in ('solid.pipe','solid.sweep','solid.loft'): refs=_feature_sketches(command)
            elif kind=='solid.cylinder': refs=[]
            else: raise CadUpdateError(f'Unsupported body producer {kind}')
            bodies[body]={'producer_name':name,'command':copy.deepcopy(command),'sketches':refs,'joins':[]}
        elif kind in ('solid.loft','solid.pipe','solid.extrude','solid.cylinder') and params.get('operation') in ('join','cut'):
            targets=params.get('targets',[])
            if len(targets)!=1 or targets[0] not in bodies or not params.get('name'):
                raise CadUpdateError('Composite feature requires one previously declared body target and a name')
            entry=bodies[targets[0]]
            entry['joins'].append(copy.deepcopy(command))
            for sketch in _feature_sketches(command):
                if sketch not in entry['sketches']: entry['sketches'].append(sketch)
        elif kind=='solid.move':
            targets=params.get('bodies',[])
            if len(targets)!=1 or targets[0] not in bodies or not params.get('name') or params.get('copy'):
                raise CadUpdateError('Composite move requires one previously declared body and a name')
            bodies[targets[0]]['joins'].append(copy.deepcopy(command))
        i+=1
    for body,entry in bodies.items():
        if any(name not in sketches for name in entry['sketches']): raise CadUpdateError(f'Missing sketch for {body}')
        entry['topology']=_body_topology(entry,sketches)
    return {'sketches':sketches,'bodies':bodies,'parameters':parameters}


def _feature_sketches(command):
    params=command['params']
    if command['command']=='solid.loft': return [s['sketch'] for s in params['sections']]
    if command['command']=='solid.pipe': return [params['path_sketch']]
    if command['command']=='solid.sweep': return [params['path_sketch'], params['sketch']]
    if command['command']=='solid.extrude': return [params['sketch']]
    if command['command'] in ('solid.move','solid.cylinder'): return []
    raise CadUpdateError('Unsupported composite feature')


def _body_topology(body,sketches):
    def structure(chunk):
        result=[]
        for step in chunk:
            op=step['command'];p=step['params']
            if op=='sketch.line': result.append([op,len(p['points']),bool(p.get('closed')),bool(p.get('construction')),p.get('ids')])
            elif op=='sketch.fillet' and len(p.get('points',[]))>1: result.append([op,len(p['points'])])
            elif op in ('sketch.ellipse','sketch.fillet','sketch.arc.three_point','sketch.arc.center_point',
                        'sketch.circle.center','sketch.slot.center_to_center'): result.append([op])
        return result
    p=body['command']['params']
    return {'producer':body['command']['command'],'sketches':[[name,structure(sketches[name])] for name in body['sketches']],
            'path_count':len(p.get('path',[])),'section_count':len(p.get('sections',[])),
            **({'joins':[[j['params']['name'], _feature_sketches(j), *([j['command'],j['params'].get('operation')] if j['command'] in ('solid.pipe','solid.extrude','solid.cylinder') else ['solid.move'] if j['command']=='solid.move' else [])] for j in body['joins']]} if body['joins'] else {})}


def classify(old,new,old_plan,new_plan):
    previous=set(old['bodies']); current=set(new['bodies'])
    preserved=[]; replaced=[]
    old_drive=old_plan.get('assembly',{}).get('drivetrain') or {}
    new_drive=new_plan.get('assembly',{}).get('drivetrain') or {}
    for name in sorted(previous & current):
        ambiguous=False
        for prefix,field in [('drivetrain_chainring_','chainrings'),('drivetrain_cog_','cassette')]:
            a=(old_drive.get('parameters') or {}).get(field) or []
            b=(new_drive.get('parameters') or {}).get(field) or []
            # Retain positional slots for scalar edits; count changes or an
            # unchanged item appearing at a different slot imply a reorder.
            moved=any(item in b and b.index(item)!=i for i,item in enumerate(a))
            if name.startswith(prefix) and (len(a)!=len(b) or moved): ambiguous=True
        if ambiguous or old['bodies'][name]['topology']!=new['bodies'][name]['topology']: replaced.append(name)
        else: preserved.append(name)
    return {'preserved':preserved,'added':sorted(current-previous),'removed':sorted(previous-current),'replaced':replaced}


def verify_source(source, expected_engine, backend):
    source=Path(source).resolve()
    try:
        manifest=json.loads((source/'manifest.json').read_text())
        if manifest['contract_version'] != expected_engine['contract_version'] or manifest['engine'] != expected_engine['engine'] or manifest['generator_versions'] != expected_engine['generator_versions'] or manifest['binary_sha256'] != expected_engine['binary_sha256'] or manifest['host_adapter']['catalog_sha256'] != expected_engine['host_adapter']['catalog_sha256'] or manifest['solidcraft_backend'] != backend:
            raise CadUpdateError('Source engine, catalog or CAD backend differs from the current runtime')
        for name,entry in manifest['artifacts'].items():
            if Path(name).name!=name: raise CadUpdateError('Invalid artifact path in source manifest')
            path=source/name
            if path.is_symlink() or not path.is_file() or path.stat().st_size!=entry['bytes'] or _sha(path)!=entry['sha256']: raise CadUpdateError(f'Source artifact integrity failed: {name}')
        if not {'frame.solidcraft','frame.step','plan.json','semantic-map.json'} <= manifest['artifacts'].keys(): raise CadUpdateError('Source predates semantic CAD mapping')
        if _sha(source/'document.json') != manifest['document_sha256']: raise CadUpdateError('Source document integrity failed')
        plan=json.loads((source/'plan.json').read_text());mapping=json.loads((source/'semantic-map.json').read_text())
        if mapping.get('schema_version') != 1 or mapping.get('plan_sha256') != _sha(source/'plan.json'): raise CadUpdateError('Source semantic map does not match its plan')
        return {'path':source,'manifest':manifest,'plan':plan,'map':mapping,'manifest_sha256':_sha(source/'manifest.json')}
    except CadUpdateError: raise
    except (OSError,ValueError,KeyError,TypeError) as exc: raise CadUpdateError('Source bundle is incomplete or invalid') from exc


def verify_inspection(index,mapping,inspection):
    """Compare actual native feature IDs and body-to-producer associations."""
    timeline={f['name']:f for f in inspection['timeline']}
    bodies={b['name']:b for b in inspection['bodies']}
    if set(bodies)!=set(index['bodies']) or set(mapping['bodies'])!=set(bodies): raise CadUpdateError('Native bodies differ from semantic map')
    if set(mapping['sketches'])!=set(index['sketches']): raise CadUpdateError('Native sketches differ from semantic map')
    for name,entry in mapping['bodies'].items():
        feature=timeline.get(entry['producer_name'])
        if not feature or feature['id']!=entry['producer_id'] or bodies[name]['feature']!=entry['producer_id'] or feature.get('error'): raise CadUpdateError(f'Body producer identity mismatch: {name}')
        for join in entry.get('joins',[]):
            feature=timeline.get(join['name'])
            if not feature or feature['id']!=join['id'] or feature.get('error') or feature.get('suppressed') or feature.get('rolled_back'):
                raise CadUpdateError(f'Body join identity mismatch: {name}')
    for name,entry in mapping['sketches'].items():
        feature=timeline.get(name)
        if not feature or feature['id']!=entry['feature_id'] or feature.get('error'): raise CadUpdateError(f'Sketch identity mismatch: {name}')


async def collect_map(call, plan, plan_path):
    index=plan_index(plan)
    inspection=await call('inspect_design',{'measure':False,'sketches':False})
    if any(f.get('error') or f.get('suppressed') or f.get('rolled_back') for f in inspection['timeline']):
        raise CadUpdateError('Native timeline has failed, suppressed or rolled-back features')
    features={f['name']:f for f in inspection['timeline']}
    actual_bodies={b['name']:b for b in inspection['bodies']}
    if set(actual_bodies)!=set(index['bodies']): raise CadUpdateError('Native body inventory does not match plan')
    sketches={}
    for name in index['sketches']:
        info=await call('execute',{'command':'sketch.inspect','params':{'sketch':name}})
        feature=features.get(name)
        if not feature or info.get('dof')!=0 or info.get('status')!='solved': raise CadUpdateError(f'Sketch is not fully solved: {name}')
        sketches[name]={'feature_id':feature['id'],'entities':[{'id':curve['id'],'type':curve['type']} for curve in info['curves']]}
    bodies={}
    for name,body in index['bodies'].items():
        feature=features.get(body['producer_name']); actual=actual_bodies[name]
        if not feature or actual['feature']!=feature['id']: raise CadUpdateError(f'Body producer mismatch: {name}')
        bodies[name]={'producer_name':body['producer_name'],'producer_id':feature['id'],'producer_type':feature['type'],
                      'sketches':body['sketches'],'topology':body['topology']}
        if body['joins']:
            joins=[]
            for command in body['joins']:
                join_name=command['params']['name']; join=features.get(join_name)
                if not join or join.get('error'): raise CadUpdateError(f'Body join missing: {join_name}')
                joins.append({'name':join_name,'id':join['id']})
            bodies[name]['joins']=joins
    mapping={'schema_version':1,'plan_sha256':_sha(Path(plan_path)),
             'topology_sha256':_digest({key:value['topology'] for key,value in bodies.items()}),
             'bodies':bodies,'sketches':sketches}
    verify_inspection(index,mapping,inspection)
    return mapping


def _aliases(value, aliases):
    if isinstance(value,str): return aliases.get(value,value)
    if isinstance(value,list): return [_aliases(item,aliases) for item in value]
    if isinstance(value,dict): return {key:_aliases(item,aliases) for key,item in value.items()}
    return value


async def _execute(call,command,params):
    return await call('execute',{'command':command,'params':params})


async def _populate_sketch(call, chunk, existing):
    """Replay sketch contents, recording backend-allocated entity IDs."""
    create=chunk[0]['params'];name=create['name']
    if existing:
        plane=create['plane']
        await _execute(call,'timeline.edit',{'feature':name,'set':{'plane':{'type':'custom','plane':plane}}})
        await _execute(call,'sketch.edit',{'sketch':name,'restore_marker':0})
        current=await _execute(call,'sketch.inspect',{})
        curves=[entry['id'] for entry in current['curves']]
        if curves: await _execute(call,'sketch.delete',{'entities':curves})
    else:
        await _execute(call,'sketch.create',create)
    aliases={}; line_count=0; ellipse_count=0; arc_count=0; circle_count=0
    for step in chunk[1:]:
        op=step['command'];p=_aliases(copy.deepcopy(step['params']),aliases)
        if op=='sketch.finish':
            result=await _execute(call,'sketch.solve',{})
            if result.get('dof')!=0 or result.get('solved') is False: raise CadUpdateError(f'Sketch is not fully constrained: {name}')
            await _execute(call,op,p);continue
        result=await _execute(call,op,p)
        curves=result.get('created',{}).get('curves',[])
        if op=='sketch.line':
            expected=step['params'].get('ids')
            if expected is None:
                expected=[f'l{line_count+i+1}' for i in range(len(curves))]
                line_count+=len(curves)
            if len(expected)!=len(curves): raise CadUpdateError(f'Line entity mapping failed: {name}')
            aliases.update(zip(expected,curves))
        elif op=='sketch.ellipse':
            ellipse_count+=1
            # The perimeter is reported separately on newer versions. Created
            # construction axes still consume line IDs in the plan's namespace.
            ellipses=[curve for curve in result.get('curves',curves) if curve.startswith('e')]
            if len(ellipses)!=1: raise CadUpdateError(f'Ellipse entity mapping failed: {name}')
            aliases[f'e{ellipse_count}']=ellipses[0]
            for axis in (curve for curve in curves if curve.startswith('l')):
                line_count+=1
                aliases[f'l{line_count}']=axis
        elif op=='sketch.circle.center':
            circle_count+=1
            if len(curves)!=1: raise CadUpdateError(f'Circle entity mapping failed: {name}')
            aliases[f'c{circle_count}']=curves[0]
        elif op=='sketch.slot.center_to_center':
            # Only the perimeter is fixed by the plan. created.curves also
            # includes a construction centre line in newer SolidCraft versions.
            curves=result.get('curves',curves)
            if len(curves)!=4 or sum(c.startswith('l') for c in curves)!=2 or sum(c.startswith('a') for c in curves)!=2:
                raise CadUpdateError(f'Slot entity mapping failed: {name}')
            for curve in curves:
                if curve.startswith('l'):
                    line_count+=1; aliases[f'l{line_count}']=curve
                else:
                    arc_count+=1; aliases[f'a{arc_count}']=curve
        elif op in ('sketch.arc.three_point','sketch.arc.center_point'):
            if len(curves)!=1: raise CadUpdateError(f'Arc entity mapping failed: {name}')
            arc_count+=1
            aliases[f'a{arc_count}']=curves[0]
        elif op=='sketch.fillet':
            count=len(step['params'].get('points',[])) or 1
            if len(curves)!=count: raise CadUpdateError(f'Fillet entity mapping failed: {name}')
            for curve in curves:
                arc_count+=1
                aliases[f'a{arc_count}']=curve
    return aliases


async def apply_revision(call,source,new_plan,new_plan_path):
    """Edit an already-open private source copy; never call new_design."""
    old_plan=source['plan'];old=plan_index(old_plan);new=plan_index(new_plan)
    before=await collect_map(call,old_plan,source['path']/'plan.json')
    if before != source['map']: raise CadUpdateError('Source native mapping does not match its recorded feature/entity identities')
    changes=classify(old,new,old_plan,new_plan)
    checkpoint=await _execute(call,'edit.checkpoint',{})
    checkpoint_id=checkpoint['checkpoint']
    try:
        # Keep downstream solids inactive while their paths and profiles are
        # updated. Intermediate disconnected pipe legs must not be rebuilt.
        await _execute(call,'timeline.roll_to',{'position':0})
        for key,expression in new['parameters'].items():
            if key not in old['parameters']: raise CadUpdateError(f'New parameter not supported in source: {key}')
            if old['parameters'][key]!=expression:
                await _execute(call,'parameters.change',{'name':key,'expression':expression})
        remove=set(changes['removed'])|set(changes['replaced'])
        # Features without sketches survive deletion of the producer's
        # sketches. Remove them explicitly before replacing their body.
        for body in sorted(remove):
            for feature in reversed(old['bodies'][body]['joins']):
                if not _feature_sketches(feature):
                    await _execute(call,'timeline.delete',{'feature':feature['params']['name']})
        sketches_to_remove=set()
        for body in remove: sketches_to_remove.update(old['bodies'][body]['sketches'])
        for name in sorted(sketches_to_remove):
            owners=[body for body,entry in old['bodies'].items() if name in entry['sketches']]
            if any(owner not in remove for owner in owners): raise CadUpdateError(f'Sketch shared with preserved body: {name}')
            await _execute(call,'timeline.delete',{'feature':name})
        for body in sorted(remove):
            if not old['bodies'][body]['sketches']:
                await _execute(call,'timeline.delete',{'feature':old['bodies'][body]['producer_name']})
        aliases_by_sketch={}
        keep_sketches=(set(old['sketches'])&set(new['sketches']))-sketches_to_remove
        timeline=await call('inspect_design',{'measure':False,'sketches':False})
        positions={feature['name']:index for index,feature in enumerate(timeline['timeline'])}
        # Edit backwards: each temporary sketch evaluation sees only unchanged
        # upstream geometry; already edited downstream features stay inactive.
        for name in sorted(keep_sketches,key=lambda name:positions[name],reverse=True):
            if old['sketches'][name]!=new['sketches'][name]:
                aliases_by_sketch[name]=await _populate_sketch(call,new['sketches'][name],True)
        additions=set(changes['added'])|set(changes['replaced'])
        new_sketches=set()
        for body in additions: new_sketches.update(new['bodies'][body]['sketches'])
        for name in sorted(new_sketches):
            if name in keep_sketches: raise CadUpdateError(f'New body unexpectedly shares preserved sketch: {name}')
            aliases_by_sketch[name]=await _populate_sketch(call,new['sketches'][name],False)
        # Same-topology producers retain their native feature IDs. Redefine
        # cylinders/extrusions/pipes as needed, translating recreated path IDs.
        for body in changes['preserved']:
            target=new['bodies'][body];old_body=old['bodies'][body];cmd=target['command'];kind=cmd['command'];params=copy.deepcopy(cmd['params'])
            aliases=aliases_by_sketch.get(target['sketches'][0],{}) if target['sketches'] else {}
            if kind in ('solid.pipe','solid.sweep'):
                # A prior revision may have recreated an auto-numbered fillet
                # in a retained sketch, even when this revision leaves it alone.
                if not aliases:
                    sketch=target['sketches'][0]
                    arcs=[e['id'] for e in before['sketches'][sketch]['entities'] if e['type']=='arc']
                    aliases={f'a{i+1}':entity for i,entity in enumerate(arcs)}
                params=_aliases(params,aliases)
            redefine = kind in ('solid.cylinder','solid.extrude','solid.pipe','solid.sweep') or (kind == 'solid.revolve' and 'profiles' in params)
            profile_changed = kind=='solid.sweep' and params['sketch'] in aliases_by_sketch
            if redefine and (cmd!=old_body['command'] or aliases or profile_changed):
                await _execute(call,'timeline.redefine',{'feature':old_body['producer_name'],'command':kind,'params':params})
            if kind=='solid.loft':
                # Recreated sketch entities invalidate SolidCraft's captured profile
                # references, even when their profile indices remain unchanged.
                if cmd!=old_body['command'] or any(name in aliases_by_sketch for name in _feature_sketches(cmd)):
                    await _execute(call,'timeline.redefine',{'feature':cmd['params']['name'],
                        'command':kind,'params':copy.deepcopy(cmd['params'])})
            for feature, prior in zip(target['joins'], old_body['joins']):
                refs=_feature_sketches(feature)
                if feature!=prior or any(name in aliases_by_sketch for name in refs):
                    params=copy.deepcopy(feature['params'])
                    if feature['command']=='solid.pipe':
                        sketch=refs[0]
                        aliases=aliases_by_sketch.get(sketch,{})
                        if not aliases:
                            arcs=[e['id'] for e in before['sketches'][sketch]['entities'] if e['type']=='arc']
                            aliases={f'a{i+1}':entity for i,entity in enumerate(arcs)}
                        params=_aliases(params,aliases)
                    try:
                        await _execute(call,'timeline.redefine',{'feature':feature['params']['name'],
                            'command':feature['command'],'params':params})
                    except RuntimeError as exc:
                        raise CadUpdateError(f"Cannot update {body} feature {feature['params']['name']}: {exc}") from exc
        for body in sorted(additions):
            target=new['bodies'][body];command=target['command'];params=copy.deepcopy(command['params'])
            if command['command'] in ('solid.pipe','solid.sweep'): params=_aliases(params,aliases_by_sketch.get(params['path_sketch'],{}))
            await _execute(call,command['command'],params)
            for join in target['joins']:
                params=copy.deepcopy(join['params'])
                if join['command']=='solid.pipe':
                    params=_aliases(params,aliases_by_sketch.get(params['path_sketch'],{}))
                await _execute(call,join['command'],params)
        await _execute(call,'timeline.roll_to',{})
        # Reapply display state for all current bodies. These are presentation
        # commands, not identity-bearing producer features.
        for step in new_plan['commands']:
            if step['command'] in ('material.assign','appearance.assign','browser.visibility'):
                await _execute(call,step['command'],step['params'])
        after=await collect_map(call,new_plan,new_plan_path)
        for body in changes['preserved']:
            if before['bodies'][body]['producer_id']!=after['bodies'][body]['producer_id']:
                raise CadUpdateError(f'Preserved producer changed identity: {body}')
            if before['bodies'][body].get('joins',[])!=after['bodies'][body].get('joins',[]):
                raise CadUpdateError(f'Preserved join features changed identity: {body}')
        for body in changes['replaced']:
            if before['bodies'][body]['producer_id']==after['bodies'][body]['producer_id']:
                raise CadUpdateError(f'Replaced producer unexpectedly retained identity: {body}')
        for name in keep_sketches:
            if before['sketches'][name]['feature_id']!=after['sketches'][name]['feature_id']:
                raise CadUpdateError(f'Preserved sketch changed identity: {name}')
        evidence={name:{'before_producer_id':before['bodies'].get(name,{}).get('producer_id'),
                        'after_producer_id':after['bodies'].get(name,{}).get('producer_id')}
                  for name in sorted(set(before['bodies']) | set(after['bodies']))}
        return {'schema_version':1,'source_document_sha256':source['manifest']['document_sha256'],
                'source_manifest_sha256':source['manifest_sha256'],**changes,
                'identity_evidence':evidence,
                'identity_scope':'Semantic body slots and native producer feature IDs; no persistent body UUID is asserted.'},after
    except BaseException:
        try: await _execute(call,'edit.restore_checkpoint',{'checkpoint':checkpoint_id})
        except BaseException: pass
        raise
