use super::*;
use serde::{Deserialize,Serialize};
use sha2::{Sha256,Digest};

#[derive(Serialize,Deserialize)]
struct Manifest {
 version:String,
 entry:PathBuf,
 inputs:BTreeMap<PathBuf,String>,
 outputs:BTreeMap<PathBuf,String>,
}

fn hash(data:&[u8])->String {
 Sha256::digest(data).iter().map(|b|format!("{b:02x}")).collect()
}

pub(super) fn stage(destination:&Path,schema:&Path,sources:&[PathBuf],bindings:&mut Files)->Result<(),String>{
let root=destination.parent().unwrap();
let path=root.join(format!(".flat-rpc-{}.json",destination.file_name().unwrap().to_str().ok_or("invalid adapter name")?));
let mut inputs=BTreeMap::new();
for source in sources{
let data=fs::read(source).map_err(|e|format!("{}: {e}",source.display()))?;
inputs.insert(source.strip_prefix(schema.parent().unwrap()).unwrap_or(source).to_owned(),hash(&data));
}
let outputs=bindings.iter().map(|(p,data)|(p.strip_prefix(root).unwrap().to_owned(),hash(data))).collect();
let manifest=Manifest{version:env!("CARGO_PKG_VERSION").into(),entry:schema.file_name().unwrap().into(),inputs,outputs};
bindings.insert(path,serde_json::to_vec_pretty(&manifest).map_err(|e|e.to_string())?);
Ok(())
}
