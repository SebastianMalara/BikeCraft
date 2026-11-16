"""Portable, versioned component parameters with explicit provenance."""
import copy
import json
import math
from importlib.resources import files
from .assembly import AssemblyDocument, add_front_end, add_seating, add_drivetrain, promote_assembly, load_project
from .models import FrameSpec
from .frontend import FrontEndSpec
from .seating import SeatingSpec
from .drivetrain import DrivetrainSpec
from .brakes import DiscBrake, RimBrake
from .pump import FramePump
from .project_edits import apply_project_changes

REGISTRY=json.loads(files('bikecraft').joinpath('data/component_library.json').read_text())
FAMILIES={v['family']:v for v in REGISTRY['families']}
SLOTS={slot: row['family'] for row in REGISTRY['families'] for slot in row['slots']}

OVERLAPPING_WHEEL_SLOTS = {'brake_front':('rotor_front',), 'rotor_front':('brake_front',), 'brake_rear':('rotor_rear',), 'rotor_rear':('brake_rear',),
                           'crank_arms':('crankset',), 'chainring_set':('crankset',), 'crankset':('crank_arms','chainring_set'), 'tire_front':('wheel_front',), 'tire_rear':('wheel_rear',),
                           'rim_front':('wheel_front',), 'rim_rear':('wheel_rear',),
                           'hub_front':('wheel_front',), 'hub_rear':('wheel_rear',),
                           'wheel_front':('tire_front','rim_front','hub_front'), 'wheel_rear':('tire_rear','rim_rear','hub_rear')}


def slot_family(slot):
    import re
    if isinstance(slot,str) and re.fullmatch(r'cable_stop:[a-z][a-z0-9-]{0,31}',slot): return 'cable_stop'
    if isinstance(slot,str) and re.fullmatch(r'cable_port:[a-z][a-z0-9-]{0,31}',slot): return 'cable_port'
    if isinstance(slot,str) and re.fullmatch(r'cable_guide:[a-z][a-z0-9-]{0,31}',slot): return 'cable_guide'
    if isinstance(slot,str) and re.fullmatch(r'accessory_boss:[a-z][a-z0-9-]{0,31}',slot): return 'accessory_boss'
    if isinstance(slot,str) and re.fullmatch(r'accessory_cage:[a-z][a-z0-9-]{0,31}',slot): return 'bottle_cage'
    if isinstance(slot,str) and re.fullmatch(r'accessory_mount:[a-z][a-z0-9-]{0,31}',slot): return 'bottle'
    return SLOTS.get(slot)

FRAME_FIELDS={'fork_length','fork_offset','lower_headset_stack','bb_width','bb_od','bb_bore'}
GROUPS={'fork':'front_end','suspension_fork':'front_end','headset':'front_end','stem':'front_end','handlebar':'front_end','seatpost':'seating','saddle':'seating','crankset':'drivetrain','crank_arms':'drivetrain','cassette':'drivetrain','pedals':'drivetrain','rear_derailleur':'drivetrain','front_derailleur':'drivetrain'}


def _leaves(value,path='/parameters'):
    if isinstance(value,dict):
        for key,child in value.items(): yield from _leaves(child,path+'/'+key.replace('~','~0').replace('/','~1'))
    elif isinstance(value,list):
        for i,child in enumerate(value): yield from _leaves(child,path+'/'+str(i))
    else: yield path


def library(): return copy.deepcopy(REGISTRY)


def _parameter_types(value,template,key=''):
    if template is None:
        return value is None or (isinstance(value,str) if key=='measurement_reference' else type(value) in (int,float) and math.isfinite(value))
    if isinstance(template,dict):
        return isinstance(value,dict) and set(value)==set(template) and all(_parameter_types(value[k],v,k) for k,v in template.items())
    if isinstance(template,list):
        return isinstance(value,list) and all(_parameter_types(x,template[0],key) for x in value)
    if type(template) is bool: return type(value) is bool
    if type(template) is int: return type(value) is int
    if isinstance(template,float): return type(value) in (int,float) and math.isfinite(value)
    return isinstance(value,str)


def validate_preset(value, *, allow_unsupported=False):
    if not isinstance(value,dict) or set(value)!={'library_version','id','revision','name','family','generator_version','geometry_level','parameters','evidence'}: raise ValueError('Invalid component preset fields')
    p=copy.deepcopy(value)
    if type(p['library_version']) is not int or p['library_version']!=1 or type(p['revision']) is not int or not 0<p['revision']<=1000000: raise ValueError('Invalid component version')
    if any(not isinstance(p[k],str) or not p[k].strip() or len(p[k])>200 for k in ('id','name')): raise ValueError('Invalid component identity')
    family=p['family']
    if not isinstance(family,str) or family not in FAMILIES or p['geometry_level']!='envelope': raise ValueError('Unsupported component family or geometry level')
    version=FAMILIES[family]['generator_version']
    if not isinstance(p['generator_version'],str) or not p['generator_version'].strip(): raise ValueError('Invalid generator version')
    if p['generator_version']!=version and not allow_unsupported: raise ValueError('Unsupported component generator version')
    params=p['parameters'];fields=FAMILIES[family]['parameter_fields']
    if not isinstance(params,dict) or set(params)!=set(fields): raise ValueError('Invalid component parameter fields')
    template=next(v['parameters'] for v in REGISTRY['presets'] if v['family']==family)
    if not _parameter_types(params,template): raise ValueError('Invalid component parameter types')
    evidence=p['evidence']
    if not isinstance(evidence,dict) or set(evidence)!=set(_leaves(params)): raise ValueError('Every component parameter requires evidence')
    for entry in evidence.values():
        if not isinstance(entry,dict) or set(entry)-{'basis','reference','note'} or entry.get('basis') not in ('assumed','declared','measured','imported'): raise ValueError('Invalid component evidence')
        reference=entry.get('reference');note=entry.get('note','')
        if reference is not None and not isinstance(reference,str) or not isinstance(note,str): raise ValueError('Invalid component evidence')
        if entry['basis'] in ('measured','imported') and not (reference or '').strip(): raise ValueError('Measured or imported evidence requires a reference')
        entry.update(reference=reference,note=note)
    if family in ('wheel','tire') and params['tire_basis']=='measured':
        reference=params['measurement_reference']
        if not isinstance(reference,str) or not reference.strip() or any(
            evidence['/parameters/'+field]['basis']!='measured' or evidence['/parameters/'+field]['reference']!=reference
            for field in ('tire_bsd_mm','tire_height_mm','tire_width_mm')):
            raise ValueError('Measured tire dimensions require matching measured evidence and reference')
    if allow_unsupported and p['generator_version']!=version: return p
    # Validate the family's existing domain model with temporary compatible
    # mates; those temporary values are never written to a project.
    if family=='wheel':
        from .assembly import WheelSpec
        WheelSpec.model_validate(params)
    elif family=='hub':
        from .assembly import WheelSpec
        diameter=params['hub_diameter_mm']
        if diameter>=900: raise ValueError('Hub diameter exceeds the supported wheel range')
        bsd=max(101,(diameter+900)/2)
        WheelSpec.model_validate({**params, 'tire_label':'Generic assumed tire','tire_bsd_mm':bsd,
            'tire_height_mm':30,'tire_width_mm':35,'rim_bsd_mm':bsd,'rim_internal_width_mm':19,
            'rim_width_mm':23,'rim_depth_mm':min(10,(bsd-diameter)/4)})
    elif family=='rim':
        from .assembly import WheelSpec
        WheelSpec.model_validate({**params, 'tire_label':'Generic assumed tire', 'tire_bsd_mm':params['rim_bsd_mm'],
            'tire_height_mm':30, 'tire_width_mm':max(11,(params['rim_internal_width_mm']+150)/2),
            'hub_old_mm':100, 'hub_diameter_mm':max(0,params['rim_bsd_mm']-2*params['rim_depth_mm'])/2,
            'axle_diameter_mm':max(0,params['rim_bsd_mm']-2*params['rim_depth_mm'])/4})
    elif family=='tire':
        from .assembly import WheelSpec
        inner=min(19,params['tire_width_mm']*.6)
        WheelSpec.model_validate({**params,'rim_bsd_mm':params['tire_bsd_mm'],
            'rim_internal_width_mm':inner,'rim_width_mm':inner+4,'rim_depth_mm':10,
            'hub_old_mm':100,'hub_diameter_mm':25,'axle_diameter_mm':10})
    elif family in ('fork','suspension_fork','headset','stem','handlebar'):
        front=FrontEndSpec().model_dump(mode='json');front.update({k:v for k,v in params.items() if k not in FRAME_FIELDS})
        if family=='suspension_fork':
            front['suspension']={'travel_mm':front.pop('suspension_travel_mm'),'compression_mm':0}
        if family in ('fork','suspension_fork'): front['stem_steerer_clamp_diameter_mm']=front['steerer_diameter_mm']
        if family=='stem': front['steerer_diameter_mm']=front['stem_steerer_clamp_diameter_mm'];front['handlebar_clamp_diameter_mm']=front['stem_bar_clamp_diameter_mm']
        if family=='handlebar': front['stem_bar_clamp_diameter_mm']=front['handlebar_clamp_diameter_mm']
        checked=FrontEndSpec.model_validate(front)
        frame=FrameSpec.model_validate({k:v for k,v in params.items() if k in FRAME_FIELDS})
        if checked.suspension: checked.suspension.mounted_length(frame)
    elif family=='chainring_set':
        shapes=params['chainring_shapes']
        if not 1 <= len(shapes) <= 3: raise ValueError('A chainring set requires one to three rings.')
        drive=DrivetrainSpec().model_dump(mode='json')
        drive['chainrings']=[{**shape,'chainline_mm':20+30*i} for i,shape in enumerate(shapes)]
        drive['selected_chainring']=0
        DrivetrainSpec.model_validate(drive)
    elif family=='front_derailleur':
        from .front_derailleur import FrontDerailleurSpec
        FrontDerailleurSpec.model_validate(params)
    elif family=='rear_derailleur':
        from .rear_derailleur import RearDerailleurSpec
        RearDerailleurSpec.model_validate(params)
    elif family in ('disc_brake','disc_caliper','disc_rotor'):
        DiscBrake.model_validate(params)
    elif family=='rim_brake_pad':
        RimBrake.model_validate({'kind':'rim',**params})
    elif family=='power_housing':
        if not (60 <= params['housing_length_mm'] <= 500
                and 40 <= params['housing_width_mm'] <= 250
                and 50 <= params['housing_height_mm'] <= 320):
            raise ValueError('Power-unit housing envelope dimensions are outside the study limits')
    elif family=='bb_shell':
        FrameSpec.model_validate(params)
    elif family=='battery':
        if not (80 <= params['battery_length_mm'] <= 650
                and 25 <= params['battery_width_mm'] <= 200
                and 25 <= params['battery_height_mm'] <= 250):
            raise ValueError('Battery envelope dimensions are outside the study limits')
    elif family in ('cable_guide','cable_port','cable_stop'):
        from .cables import CableGuide
        CableGuide.model_validate({'id':'preset','kind':'stop' if family=='cable_stop' else 'port' if family=='cable_port' else 'guide',**params})
    elif family in ('bottle','bottle_cage','accessory_boss'):
        from .accessories import AccessoryMount
        AccessoryMount.model_validate({'id':'preset', **params})
    elif family=='seat_sleeve':
        from .models import SeatSleeve
        SeatSleeve.model_validate(params)
    elif family=='stay_bridge':
        from .rear_triangle import Bridge
        Bridge.model_validate({'from_dropout_mm':100, **params})
    elif family=='rear_dropout':
        from .rear_triangle import Dropouts
        Dropouts.model_validate(params)
    elif family=='frame_bag':
        from .cargo import FrameBag
        FrameBag.model_validate(params)
    elif family=='rack_load':
        from .cargo import RackLoad
        RackLoad.model_validate(params)
    elif family=='pannier':
        from .cargo import Pannier
        Pannier.model_validate(params)
    elif family=='rear_rack':
        from .rack import RearRack
        RearRack.model_validate(params)
    elif family=='fender':
        from .fenders import Fender
        Fender.model_validate(params)
    elif family=='frame_pump':
        FramePump.model_validate({**params, 'compression_mm':0})
    elif family in ('seatpost','saddle'):
        seat=SeatingSpec().model_dump(mode='json');seat.update(params)
        if family=='seatpost': seat['insertion_mm']=max(120,seat['minimum_insertion_mm']);seat['exposed_length_mm']=max(220,seat['dropper_travel_mm']+10)
        SeatingSpec.model_validate(seat)
    else:
        drive=DrivetrainSpec().model_dump(mode='json');drive.update(params);drive['selected_chainring']=0;drive['selected_cog']=0
        DrivetrainSpec.model_validate(drive)
    return p


def validate_library(value):
    if not isinstance(value,dict) or set(value)!={'library_version','presets'} or type(value['library_version']) is not int or value['library_version']!=1 or not isinstance(value['presets'],list) or len(value['presets'])>1000: raise ValueError('Invalid component library')
    presets=[validate_preset(x) for x in value['presets']]; ids=[(p['id'],p['revision']) for p in presets]
    if len(set(ids))!=len(ids): raise ValueError('Duplicate component id and revision')
    families={}
    for preset in presets:
        previous=families.setdefault(preset['id'],preset['family'])
        if previous!=preset['family']: raise ValueError('Component id cannot change family across revisions')
    return {'library_version':1,'presets':presets}


def parameters(document,slot):
    if slot_family(slot) is None: raise ValueError('Unknown component slot')
    if not isinstance(document,AssemblyDocument): raise ValueError('Component slot is not present')
    family=slot_family(slot)
    if family=='cable_stop':
        item=next((g for g in (document.cables.guides if document.cables else []) if g.id==slot.removeprefix('cable_stop:') and g.kind=='stop'),None)
        if item is None: raise ValueError('Configure the selected cable stop before applying a preset.')
        data=item.model_dump(mode='json')
    elif family=='cable_port':
        item=next((g for g in (document.cables.guides if document.cables else []) if g.id==slot.removeprefix('cable_port:') and g.kind=='port'),None)
        if item is None: raise ValueError('Configure the selected cable port before applying a preset.')
        data=item.model_dump(mode='json')
    elif family=='cable_guide':
        item=next((g for g in (document.cables.guides if document.cables else []) if g.id==slot.removeprefix('cable_guide:') and g.kind=='guide'),None)
        if item is None: raise ValueError('Configure the selected cable guide before applying a preset.')
        data=item.model_dump(mode='json')
    elif family=='accessory_boss':
        item=next((m for m in document.accessories if m.id==slot.removeprefix('accessory_boss:')),None)
        if item is None: raise ValueError('Configure the selected accessory mount before applying a boss preset.')
        data=item.model_dump(mode='json')
    elif family=='bottle_cage':
        item=next((m for m in document.accessories if m.id==slot.removeprefix('accessory_cage:') and m.equipment=='cage'),None)
        if item is None: raise ValueError('Configure the selected accessory mount as a cage.')
        data=item.model_dump(mode='json')
    elif family=='bottle':
        item=next((m for m in document.accessories if m.id==slot.split(':',1)[1] and m.equipment=='bottle'),None)
        if item is None: raise ValueError('Configure the selected accessory mount as a bottle.')
        data=item.model_dump(mode='json')
    elif family in ('wheel','tire','rim','hub'): data=getattr(document.wheels,slot.split('_',1)[1]).model_dump(mode='json')
    elif family=='chainring_set':
        if document.drivetrain is None: raise ValueError('Configure a drivetrain before applying a chainring set.')
        return {'chainring_shapes':[{'teeth':ring.teeth,'thickness_mm':ring.thickness_mm} for ring in document.drivetrain.chainrings]}
    elif family=='front_derailleur':
        if document.drivetrain is None or document.drivetrain.front_derailleur is None: raise ValueError('Component slot is not present')
        data=document.drivetrain.front_derailleur.model_dump(mode='json')
    elif family=='rear_derailleur':
        if document.drivetrain is None or document.drivetrain.rear_derailleur is None: raise ValueError('Component slot is not present')
        data=document.drivetrain.rear_derailleur.model_dump(mode='json')
    elif family=='bb_shell':
        data=document.frame.geometry.model_dump(mode='json')
    elif family=='seat_sleeve':
        sleeve=getattr(document.frame.geometry,slot)
        if sleeve is None: raise ValueError('Component slot is not present')
        data=sleeve.model_dump(mode='json')
    elif family=='stay_bridge':
        triangle=document.frame.geometry.rear_triangle
        if triangle is None or slot not in triangle.bridges: raise ValueError('Component slot is not present')
        data=triangle.bridges[slot].model_dump(mode='json')
    elif family=='rear_dropout':
        if document.frame.geometry.rear_triangle is None: raise ValueError('Component slot is not present')
        data=document.frame.geometry.rear_triangle.dropouts.model_dump(mode='json')
    elif family=='frame_bag':
        if not document.cargo or document.cargo.frame_bag is None: raise ValueError('Component slot is not present')
        data=document.cargo.frame_bag.model_dump(mode='json')
    elif family=='rack_load':
        if not document.cargo or document.cargo.rack_load is None: raise ValueError('Component slot is not present')
        data=document.cargo.rack_load.model_dump(mode='json')
    elif family=='pannier':
        pannier=getattr(document.cargo,slot) if document.cargo else None
        if pannier is None: raise ValueError('Component slot is not present')
        data=pannier.model_dump(mode='json')
    elif family=='rear_rack':
        if document.rack is None: raise ValueError('Component slot is not present')
        data=document.rack.model_dump(mode='json')
    elif family=='fender':
        fender=getattr(document.fenders,slot.removeprefix('fender_')) if document.fenders else None
        if fender is None: raise ValueError('Component slot is not present')
        data=fender.model_dump(mode='json')
    elif family=='frame_pump':
        if document.pump is None: raise ValueError('Component slot is not present')
        data=document.pump.model_dump(mode='json')
    elif family=='rim_brake_pad':
        brake=getattr(document.brakes,slot.removeprefix('rim_pad_')) if document.brakes else None
        if not isinstance(brake,RimBrake): raise ValueError('Component slot is not a rim brake')
        data=brake.model_dump(mode='json')
    elif family in ('disc_brake','disc_caliper','disc_rotor'):
        side=slot.split('_',1)[1]
        brake=getattr(document.brakes,side) if document.brakes else None
        if brake is None or isinstance(brake,RimBrake): raise ValueError('Component slot is not a disc brake')
        data=brake.model_dump(mode='json')
        if family=='disc_caliper' and 'caliper_envelope' not in data:
            from .brakes import CaliperEnvelope
            data['caliper_envelope']=CaliperEnvelope().model_dump(mode='json')
    else:
        group=getattr(document,GROUPS[family])
        if group is None: raise ValueError('Component slot is not present')
        data={**document.frame.geometry.model_dump(mode='json'),**group.model_dump(mode='json')}
        if family=='suspension_fork':
            if group.suspension is None: raise ValueError('Component slot is not a suspension fork')
            data['suspension_travel_mm']=group.suspension.travel_mm
    return {k:data[k] for k in FAMILIES[family]['parameter_fields']}


def extract(document,slot,id,name,revision=1):
    family=slot_family(slot)
    if family is None: raise ValueError('Unknown component slot')
    doc=load_project(document);params=parameters(doc,slot)
    evidence={path:{'basis':'assumed','reference':None,'note':'Extracted from project; not independently verified.'} for path in _leaves(params)}
    previous=[]
    for candidate_slot in (slot,*OVERLAPPING_WHEEL_SLOTS.get(slot,())):
        try:
            candidate=validate_preset(doc.component_presets.get(candidate_slot))
            if candidate['family']==slot_family(candidate_slot): previous.append(candidate)
        except (ValueError,TypeError,KeyError): pass
    def leaf(value,path):
        for part in path.split('/')[2:]:
            part=part.replace('~1','/').replace('~0','~')
            value=value[int(part)] if isinstance(value,list) else value[part]
        return value
    for path in evidence:
        for candidate in previous:
            if path not in candidate['evidence']: continue
            try:
                parts=path.split('/')
                if len(parts)>3 and parts[2] in ('chainrings','cassette'):
                    old_items=candidate['parameters'][parts[2]];new_items=params[parts[2]];index=int(parts[3])
                    same_item=len(old_items)==len(new_items) and old_items[index]==new_items[index]
                else: same_item=True
                if family in ('wheel','tire') and path in ('/parameters/tire_bsd_mm','/parameters/tire_height_mm','/parameters/tire_width_mm'):
                    same_item=same_item and all(candidate['parameters'][key]==params[key] for key in ('tire_basis','measurement_reference'))
                if same_item and leaf(candidate['parameters'],path)==leaf(params,path): evidence[path]=candidate['evidence'][path];break
            except (KeyError,IndexError,ValueError,TypeError): pass
        else:
            field=path.removeprefix('/parameters/')
            if field in FRAME_FIELDS:
                entry=doc.frame.evidence.get(field)
                if entry and entry.basis in ('measured','imported') and (entry.reference or '').strip():
                    evidence[path]={'basis':entry.basis,'reference':entry.reference,'note':entry.note}
            elif family in ('wheel','tire') and field in ('tire_bsd_mm','tire_height_mm','tire_width_mm') and params['tire_basis']=='measured' and (params['measurement_reference'] or '').strip():
                evidence[path]={'basis':'measured','reference':params['measurement_reference'],'note':'Tire measurement recorded in project.'}
    return validate_preset({'library_version':1,'id':id,'revision':revision,'name':name,'family':family,'generator_version':FAMILIES[family]['generator_version'],'geometry_level':'envelope','parameters':params,'evidence':evidence})


def inspect(document):
    doc=load_project(document)
    if not isinstance(doc,AssemblyDocument): return {'bindings':[]}
    rows=[]
    for slot,preset in sorted(doc.component_presets.items()):
        try:
            normalized=validate_preset(preset,allow_unsupported=True)
            if slot_family(slot) is None or normalized['family']!=slot_family(slot) or normalized['generator_version']!=FAMILIES[normalized['family']]['generator_version']: status='unsupported_generator'
            else:
                try: status='matching' if parameters(doc,slot)==normalized['parameters'] else 'modified'
                except ValueError: status='missing_target' if slot.startswith(('accessory_mount:','accessory_cage:','accessory_boss:','cable_guide:','cable_port:','cable_stop:')) else 'modified'
        except (ValueError,TypeError,KeyError): status='unsupported_generator'
        rows.append({'slot':slot,'preset':preset,'status':status})
    return {'bindings':rows}


def apply(document,slot,preset):
    preset=validate_preset(preset)
    if slot_family(slot)!=preset['family']: raise ValueError('Component family does not match slot')
    original=load_project(document);warnings=[];doc=original
    existing_bindings=getattr(original,'component_presets',{})
    if (slot=='fork' and 'suspension_fork' in existing_bindings) or (slot=='suspension_fork' and 'fork' in existing_bindings):
        warnings.append('The existing fork preset binding will be replaced.')
    overlap=OVERLAPPING_WHEEL_SLOTS.get(slot,())
    if any(other in existing_bindings for other in overlap):
        warnings.append('The previous rotor preset binding will be replaced.' if slot.startswith(('brake_','rotor_')) else 'The existing overlapping drivetrain preset bindings will be replaced.' if slot in ('crank_arms','crankset','chainring_set') else 'The overlapping wheel or component preset bindings will be replaced.' if slot.startswith('hub_') or any(other.startswith('hub_') and other in existing_bindings for other in overlap) else 'The overlapping wheel, tire or rim preset bindings will be replaced.' if slot.startswith('rim_') or any(other.startswith('rim_') and other in existing_bindings for other in overlap) else 'The overlapping wheel or tire preset binding will be replaced.')
    if isinstance(doc,AssemblyDocument):
        for old in doc.component_presets.values():
            if old.get('id')==preset['id'] and old.get('family')!=preset['family']:
                raise ValueError('Component id cannot change family across revisions')
            if old.get('id')==preset['id'] and old.get('revision')==preset['revision']:
                try: existing=validate_preset(old,allow_unsupported=True)
                except (ValueError,TypeError,KeyError): raise ValueError('Existing component revision conflicts with this preset') from None
                if existing!=preset: raise ValueError('Existing component revision conflicts with this preset')
    if not isinstance(doc,AssemblyDocument): doc=promote_assembly(doc);warnings.append('Promoted frame to assembly with generic wheel assumptions.')
    family=preset['family'];group=GROUPS.get(family)
    if family=='bb_shell': warnings.append('Generic bottom bracket shell envelope only; thread, interface and compatibility are not verified.')
    if family=='front_derailleur' and (doc.drivetrain is None or doc.drivetrain.front_derailleur is None):
        warnings.append('Added generic front derailleur pose assumptions; mounting dimensions require review.')
    if family=='rear_derailleur' and (doc.drivetrain is None or doc.drivetrain.rear_derailleur is None):
        warnings.append('Added generic rear derailleur pose assumptions; mounting dimensions require review.')
    if family in ('cable_guide','cable_port','cable_stop'): parameters(doc,slot)
    if family=='chainring_set':
        parameters(doc,slot)
        if len(doc.drivetrain.chainrings)!=len(preset['parameters']['chainring_shapes']): raise ValueError('The chainring count must match the installed drivetrain.')
    if family=='crank_arms' and doc.drivetrain is None: raise ValueError('Configure a drivetrain before applying crank arms.')
    if family in ('bottle','bottle_cage','accessory_boss','crank_arms'): parameters(doc,slot)
    if slot=='hub_rear' and doc.frame.geometry.rear_triangle is not None:
        hole=doc.frame.geometry.rear_triangle.dropouts.axle_diameter_mm
        if preset['parameters']['axle_diameter_mm'] > hole + 1e-6:
            raise ValueError('Rear hub axle diameter exceeds the declared dropout hole.')
    if family=='seat_sleeve' and getattr(doc.frame.geometry,slot) is None:
        raise ValueError('Configure the selected seat sleeve before applying a preset.')
    if family=='stay_bridge' and (doc.frame.geometry.rear_triangle is None or slot not in doc.frame.geometry.rear_triangle.bridges):
        raise ValueError('Configure the selected stay bridge before applying a preset.')
    if family=='rear_dropout' and doc.frame.geometry.rear_triangle is None:
        raise ValueError('Configure the rear triangle before applying a dropout plate preset.')
    if family in ('pannier','rack_load') and doc.rack is None:
        raise ValueError('Rack cargo requires a configured rear rack.')
    if family=='rack_load' and (not doc.cargo or doc.cargo.rack_load is None):
        warnings.append('Added generic rack load position assumptions; review the load placement.')
    if family=='pannier' and (not doc.cargo or getattr(doc.cargo,slot) is None):
        warnings.append('Added generic pannier installation assumptions; mounting dimensions require review.')
    if family=='rear_rack' and doc.rack is None:
        warnings.append('Added generic rack installation assumptions; mounting dimensions require review.')
    if family=='fender' and (not doc.fenders or getattr(doc.fenders,slot.removeprefix('fender_')) is None):
        warnings.append('Added generic fender installation assumptions; mounting dimensions require review.')
    if family=='frame_pump' and doc.pump is None:
        warnings.append('Added generic pump installation assumptions; mounting dimensions require review.')
    if family=='rim_brake_pad' and doc.brakes and isinstance(getattr(doc.brakes,slot.removeprefix('rim_pad_')), DiscBrake):
        raise ValueError('Remove the existing disc brake before applying a rim brake pad preset.')
    if family=='rim_brake_pad' and (not doc.brakes or getattr(doc.brakes,slot.removeprefix('rim_pad_')) is None):
        warnings.append('Added generic rim brake installation assumptions; mounting dimensions require review.')
    if family in ('disc_caliper','disc_rotor'): parameters(doc,slot)
    if family=='disc_brake' and doc.brakes and isinstance(getattr(doc.brakes,slot.removeprefix('brake_')), RimBrake):
        raise ValueError('Remove the existing rim brake before applying a disc brake preset.')
    if family=='disc_brake' and (not doc.brakes or getattr(doc.brakes,slot.removeprefix('brake_')) is None):
        warnings.append('Added generic brake installation assumptions; mounting dimensions require review.')
    if family in ('crankset','cassette') and doc.drivetrain is not None and doc.drivetrain.chain_pitch_mm != preset['parameters']['chain_pitch_mm']:
        raise ValueError('Component chain pitch differs from the existing drivetrain.')
    if group and getattr(doc,group) is None:
        doc={'front_end':add_front_end,'seating':add_seating,'drivetrain':add_drivetrain}[group](doc)
        warnings.append('Added generic '+group+' assumptions.')
    changes={k:v for k,v in preset['parameters'].items() if k in FRAME_FIELDS}
    group_changes={k:v for k,v in preset['parameters'].items() if k not in FRAME_FIELDS}
    if family=='suspension_fork':
        travel=group_changes.pop('suspension_travel_mm')
        current=doc.front_end.suspension
        group_changes['suspension']={'travel_mm':travel,'compression_mm':current.compression_mm if current else 0}
    kwargs={}
    if family=='seat_sleeve':
        sleeve=getattr(doc.frame.geometry,slot).model_dump(mode='json')
        changes[slot]={**sleeve,**group_changes}
        kwargs['wheel_changes']={}
    elif family=='stay_bridge':
        triangle=doc.frame.geometry.rear_triangle.model_dump(mode='json')
        triangle['bridges'][slot].update(group_changes)
        changes['rear_triangle']=triangle
        kwargs['wheel_changes']={}
    elif family=='rear_dropout':
        triangle=doc.frame.geometry.rear_triangle.model_dump(mode='json')
        triangle['dropouts'].update(group_changes)
        changes['rear_triangle']=triangle
        kwargs['wheel_changes']={}
    elif family in ('wheel','tire','rim','hub'): kwargs['wheel_changes']={slot.split('_',1)[1]:group_changes}
    elif family in ('disc_brake','disc_caliper','disc_rotor'): kwargs['wheel_changes']={}; kwargs['brake_changes']={slot.split('_',1)[1]:group_changes}
    elif family=='rim_brake_pad': kwargs['wheel_changes']={}; kwargs['brake_changes']={slot.removeprefix('rim_pad_'):{'kind':'rim',**group_changes}}
    elif family=='chainring_set':
        rings=[{**ring.model_dump(mode='json'),**shape} for ring,shape in zip(doc.drivetrain.chainrings,group_changes['chainring_shapes'])]
        kwargs['wheel_changes']={}; kwargs['drivetrain_changes']={'chainrings':rings}
    elif family=='front_derailleur':
        previous=doc.drivetrain.front_derailleur.model_dump(mode='json') if doc.drivetrain.front_derailleur else {}
        kwargs['wheel_changes']={}; kwargs['drivetrain_changes']={'front_derailleur':{**previous,**group_changes}}
    elif family=='rear_derailleur':
        previous=doc.drivetrain.rear_derailleur.model_dump(mode='json') if doc.drivetrain.rear_derailleur else {}
        pitch=doc.drivetrain.chain_pitch_mm
        radius=lambda n: pitch/(2*math.sin(math.pi/n))
        if group_changes['cage_length_mm'] <= radius(group_changes['guide_teeth'])+radius(group_changes['tension_teeth'])+1e-8:
            raise ValueError('Rear derailleur pulley pitch circles overlap or touch at the installed chain pitch.')
        kwargs['wheel_changes']={}; kwargs['drivetrain_changes']={'rear_derailleur':{**previous,**group_changes}}
    elif family in ('frame_pump','fender','rear_rack','pannier','frame_bag','rack_load','bottle','bottle_cage','accessory_boss','cable_guide','cable_port','cable_stop','bb_shell'): kwargs['wheel_changes']={}
    else: kwargs['wheel_changes']={}; kwargs[group+'_changes']=group_changes
    doc=apply_project_changes(doc,changes,**kwargs)
    if family in ('pannier','frame_bag','rack_load'):
        from .cargo import apply_cargo
        from .assembly import resolve_assembly
        cargo=apply_cargo(doc.cargo,{slot:group_changes})
        doc=doc.model_copy(update={'cargo':cargo})
        resolved=resolve_assembly(doc)
        if family=='rack_load' and resolved['cargo']['rack_load']['support']!='contained':
            raise ValueError('Rack load must remain within the rack deck. Adjust the load position or dimensions.')
    if family=='rear_rack':
        from .rack import RearRack
        from .assembly import resolve_assembly
        previous=doc.rack.model_dump(mode='json') if doc.rack else {}
        rack=RearRack.model_validate({**previous, **group_changes})
        doc=doc.model_copy(update={'rack':rack})
        resolve_assembly(doc)
    if family=='fender':
        from .fenders import apply_fender_changes
        from .assembly import resolve_assembly
        fenders=apply_fender_changes(doc.fenders,{slot.removeprefix('fender_'):group_changes})
        doc=doc.model_copy(update={'fenders':fenders})
        resolve_assembly(doc)
    if family=='frame_pump':
        from .assembly import resolve_assembly
        previous=doc.pump.model_dump(mode='json') if doc.pump else {}
        pump=FramePump.model_validate({**previous, **group_changes})
        doc=doc.model_copy(update={'pump':pump})
        resolve_assembly(doc)
    if family in ('cable_guide','cable_port','cable_stop'):
        from .cables import CableLayout
        from .assembly import resolve_assembly
        layout=doc.cables.model_dump(mode='json')
        for guide in layout['guides']:
            if guide['id']==slot.split(':',1)[1]: guide.update(group_changes)
        doc=doc.model_copy(update={'cables':CableLayout.model_validate(layout)})
        resolve_assembly(doc)
    if family in ('bottle','bottle_cage','accessory_boss'):
        from .accessories import AccessoryMount
        from .assembly import resolve_assembly
        mounts=[AccessoryMount.model_validate({**m.model_dump(mode='json'),**group_changes}) if m.id==slot.split(':',1)[1] else m for m in doc.accessories]
        doc=doc.model_copy(update={'accessories':mounts})
        resolved=resolve_assembly(doc)
        if family=='accessory_boss':
            target=next(m for m in doc.accessories if m.id==slot.split(':',1)[1])
            found=next(m for m in resolved['accessories']['mounts'] if m['id']==target.id)
            if target.equipment!='bosses' and found['equipment_status']!='aligned': raise ValueError('Configure aligned cage bosses before applying the preset.')
        if family=='bottle_cage':
            found=next((m for m in resolved['accessories']['mounts'] if m['id']==slot.split(':',1)[1]),None)
            if not found or found['equipment_status']!='aligned': raise ValueError('Configure aligned cage bosses before applying the preset.')
    data=doc.model_dump(mode='json')
    if family in ('fork','suspension_fork'):
        data.get('component_presets',{}).pop('suspension_fork' if family=='fork' else 'fork',None)
    if family in ('wheel','tire'): data['wheels'][slot.split('_',1)[1]].update(group_changes)
    for other in overlap: data.get('component_presets',{}).pop(other,None)
    if family in ('bottle','bottle_cage'):
        other=('accessory_mount:' if family=='bottle_cage' else 'accessory_cage:')+slot.split(':',1)[1]
        if data.get('component_presets',{}).pop(other,None) is not None:
            warnings.append('The previous bottle or cage preset binding will be replaced.')
    data.setdefault('component_presets',{})[slot]=preset
    doc=AssemblyDocument.model_validate(data)
    from .geometry import solve
    from .assembly import effective_frame
    solve(effective_frame(doc))
    if slot in ('fork','suspension_fork','wheel_front','hub_front'):
        if doc.front_end is None: warnings.append('Front hub fit is not evaluated without a fork.')
        elif doc.front_end.fork_axle_diameter_mm is None: warnings.append('Front hub fit checks OLD only; fork axle diameter is unknown.')
    if slot=='wheel_rear': warnings.append('Rear hub fit checks OLD only; dropout and axle standards are not evaluated.')
    if slot=='hub_rear': warnings.append('Rear dropout axle hole is checked only when declared; axle standards and endcaps are not certified.')
    if family=='hub': warnings.append('Generic hub envelope only; axle interface, endcaps and compatibility are not certified.')
    if family=='rim': warnings.append('Generic rim envelope only; tire and hub compatibility are not certified.')
    if family=='tire': warnings.append('Nominal tire envelope only; installed fit and clearance require separate checks.')
    if family=='suspension_fork': warnings.append('Generic suspension fork envelope only; mounting, damping and compatibility are not verified.')
    if family=='front_derailleur':
        warnings.append('Generic front derailleur cage envelope only; shifting, mounting and compatibility are not verified.')
        if not doc.drivetrain.front_derailleur.show_cage:
            warnings.append('The front derailleur cage remains hidden in this project.')
        elif len(doc.drivetrain.chainrings)<2:
            warnings.append('The front derailleur cage requires multiple chainrings to appear.')
    if family=='rear_derailleur': warnings.append('Generic rear derailleur envelope only; shifting, mounting and compatibility are not verified.')
    if family=='disc_caliper': warnings.append('Generic caliper envelope only; shape, mounting and compatibility are not verified.')
    if family in ('disc_brake','disc_rotor'): warnings.append('Generic rotor envelope only; rotor mounting, caliper and frame compatibility are not verified.')
    if family=='rim_brake_pad': warnings.append('Generic rim brake pad envelopes only; mounting and compatibility are not verified.')
    if family=='cable_stop': warnings.append('Generic cable housing stop envelope; mounting and compatibility are not verified.')
    if family=='cable_port': warnings.append('Generic cable port envelope; mounting and compatibility are not verified.')
    if family=='cable_guide': warnings.append('Generic cable guide envelope only; mounting and compatibility are not verified.')
    if family=='accessory_boss': warnings.append('Generic boss envelope with nominal 5 mm bore; thread, mounting and compatibility are not verified.')
    if family=='bottle_cage': warnings.append('Generic cage based on nominal bottle dimensions; shape, mounting and compatibility are not verified.')
    if family=='bottle': warnings.append('Generic bottle envelope only; mounting and compatibility are not verified.')
    if family=='seat_sleeve': warnings.append('Generic seat sleeve only; assembly, manufacturing and compatibility are not verified.')
    if family=='stay_bridge': warnings.append('Generic stay bridge section only; mounting, manufacturing and compatibility are not verified.')
    if family=='rear_dropout': warnings.append('Generic paired dropout plate envelopes only; axle interface, mounting and compatibility are not verified.')
    if family=='frame_bag': warnings.append('Generic frame bag envelope only; mounting and compatibility are not verified.')
    if family=='frame_pump': warnings.append('Generic pump envelope only; mounting and compatibility are not verified.')
    if family=='fender': warnings.append('Generic fender shell only; mounting and compatibility are not verified.')
    if family=='rear_rack': warnings.append('Generic rack envelope only; mounting, load capacity and compatibility are not verified.')
    if family=='rack_load': warnings.append('Generic rack load envelope only; restraint, capacity and compatibility are not verified.')
    if family=='pannier': warnings.append('Generic pannier envelope only; mounting, load capacity and compatibility are not verified.')
    if family=='chainring_set': warnings.append('Generic chainring study dimensions; mounting, bolt pattern and compatibility are not verified.')
    if family=='crank_arms': warnings.append('Generic crank envelope only; spindle interface, mounting and compatibility are not verified.')
    if family in ('crankset','cassette'): warnings.append('Chain pitch is shared by chainrings and cassette; chain compatibility is not verified.')
    before=original.model_dump(mode='json');after=doc.model_dump(mode='json')
    def diff(a,b,path=''):
        if isinstance(a,dict) and isinstance(b,dict):
            return sum((diff(a.get(k),b.get(k),path+'/'+k.replace('~','~0').replace('/','~1')) for k in sorted(set(a)|set(b))),[])
        return [] if a==b else [{'path':path,'before':a,'after':b}]
    return {'document':after,'changes':diff(before,after),'warnings':warnings}
