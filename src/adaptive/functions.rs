use crate::{
    ir, modules,
    source::{ProjectError, Span},
};
use std::ops::Range;

#[derive(Clone)]
pub(crate) struct Body {
    pub module: usize,
    pub name: Span,
    pub exported: bool,
    pub parameters: Vec<Span>,
    pub ops: ir::Resolved,
    pub instances: Range<usize>,
    pub external: Option<ir::ForeignFunction>,
}

pub(crate) struct Context<'a, 'source> {
    pub sources: &'a [modules::Source<'source>],
    pub profile: ir::Profile,
    pub signatures: &'a [ir::Signature],
    pub variants: &'a [Option<ir::Specialization>],
    pub records: &'a [ir::Record],
}

impl Context<'_, '_> {
    pub(crate) fn functions(
        &self,
        bodies: Vec<Body>,
        parallel: bool,
    ) -> (Result<Vec<ir::Function>, ProjectError>, usize) {
        // Resolve all bodies before starting workers. Only successful graph
        // and resolution phases enter this stage.
        #[cfg(not(target_arch = "wasm32"))]
        if parallel && bodies.len() >= 2 {
            return self.parallel_functions(&bodies);
        }
        #[cfg(target_arch = "wasm32")]
        let _ = parallel;
        (self.batch(bodies), 1)
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn parallel_functions(
        &self,
        bodies: &[Body],
    ) -> (Result<Vec<ir::Function>, ProjectError>, usize) {
        const MAX_WORKERS: usize = 4;
        let chunks: Vec<_> = bodies.chunks(bodies.len().div_ceil(MAX_WORKERS)).collect();
        std::thread::scope(|scope| {
            let workers: Vec<_> = chunks[1..]
                .iter()
                .map(|chunk| {
                    std::thread::Builder::new()
                        .spawn_scoped(scope, move || self.batch(chunk.iter().cloned()))
                        .ok()
                })
                .collect();

            // Observe results in source order, regardless of CPU scheduling.
            // If the host cannot create a worker, check its batch in order
            // on the current thread.
            let used = 1 + workers.iter().filter(|worker| worker.is_some()).count();
            let output = self
                .batch(chunks[0].iter().cloned())
                .and_then(|mut output| {
                    for (worker, chunk) in workers.into_iter().zip(&chunks[1..]) {
                        let mut checked = match worker {
                            Some(worker) => worker.join().expect("compiler worker panicked")?,
                            None => self.batch(chunk.iter().cloned())?,
                        };
                        output.append(&mut checked);
                    }
                    Ok(output)
                });
            (output, used)
        })
    }

    fn batch(
        &self,
        bodies: impl IntoIterator<Item = Body>,
    ) -> Result<Vec<ir::Function>, ProjectError> {
        let mut functions = Vec::new();
        for Body {
            module,
            name,
            exported,
            parameters,
            ops,
            instances,
            mut external,
        } in bodies
        {
            let source = &self.sources[module];
            let mut remaining_parameters = Some(parameters);
            let mut remaining_ops = Some(ops);
            for index in instances.clone() {
                let last = index + 1 == instances.end;
                let body = if last {
                    remaining_ops.take().unwrap()
                } else {
                    remaining_ops.as_ref().unwrap().clone()
                };
                let parameters = if last {
                    remaining_parameters.take().unwrap()
                } else {
                    remaining_parameters.as_ref().unwrap().clone()
                };
                let (code, origins) = if external.is_some() {
                    (Vec::new(), Vec::new())
                } else {
                    ir::typecheck(
                        &source.bytes,
                        body,
                        self.profile,
                        (self.signatures, self.variants),
                        Some(&self.signatures[index]),
                        &parameters,
                        self.records,
                    )
                    .map_err(|e| source.error(e))?
                };
                functions.push(ir::Function {
                    module,
                    exported,
                    specialization: self.variants[index],
                    external: external.take(),
                    name,
                    parameters,
                    code,
                    origins,
                });
            }
        }
        Ok(functions)
    }
}
