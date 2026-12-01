//! Reading what a model answered: the one JSON object in it, decoded.

/// The one JSON object in an answer: from the first `{` to the last `}`, which sees through a
/// code fence or a sentence the model could not help adding.
pub fn object_in(answer: &str) -> Result<&str, String> {
    match (answer.find('{'), answer.rfind('}')) {
        (Some(from), Some(to)) if from < to => Ok(&answer[from..=to]),
        _ => Err("it holds no JSON object".to_string()),
    }
}

pub fn said<T: serde::de::DeserializeOwned>(json: &str) -> Result<T, String> {
    ipc::decode::<T>("answer", json.as_bytes()).map_err(|why| why.why)
}
