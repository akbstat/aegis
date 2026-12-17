//! The tools over the CRF.
//!
//! The agent can read the CRF and it can write to it. Fourteen tools
//! cover the domain annotations, the annotations, the forms, and the flag
//! that says a form, an item, an option or a unit was never filled in.
//!
//! Every tool's code is the name of the command it wraps, so that the
//! names the model calls and the names in the code are one vocabulary.
//! The four that mark something as not submitted are the exception: they
//! are new capabilities rather than the ordinary updates, and they are
//! named for what they do.
//!
//! The four that mark something as not submitted set that flag and
//! nothing else. The application's interface deletes an owner's
//! annotations when it marks that owner as not submitted; these tools do
//! not. A tool whose blast radius is one field should not destroy
//! user-written notes as a side effect, and each of the four says so in
//! its description, so that the model is not misled about what happened.
//!
//! A tool's failure reaches the model as a plain message. The detail
//! behind it stays in the log.

use std::sync::Arc;

use agent_runner::ToolSpec;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::commands::crf::annotation::{
    create_crf_annotation_impl, delete_crf_annotation_impl, update_crf_annotation_impl,
};
use crate::commands::crf::domain_annotation::{
    create_crf_domain_annotation_impl, delete_crf_domain_annotation_impl,
    list_crf_domain_annotations_by_form_impl, update_crf_domain_annotation_impl,
};
use crate::commands::crf::form::{
    get_crf_form_details_impl, list_crf_forms_by_version_impl, list_crf_reference_forms_impl,
    update_crf_form_impl,
};
use crate::commands::crf::item::update_crf_item_impl;
use crate::commands::crf::option::update_crf_option_impl;
use crate::commands::crf::unit::update_crf_unit_impl;
use crate::http::crf::annotation::{CreateAnnotationRequest, UpdateAnnotationRequest};
use crate::http::crf::domain_annotation::{
    CreateDomainAnnotationRequest, UpdateDomainAnnotationRequest,
};
use crate::http::crf::form::{
    AnnotationOwner, AnnotationViewResponse, CrfFormDetailResponse, CrfFormViewResponse,
    DomainAnnotationViewResponse, UpdateCrfFormRequest,
};
use crate::http::crf::item::{CrfItemViewResponse, UpdateCrfItemRequest};
use crate::http::crf::option::{CrfOptionViewResponse, UpdateCrfOptionRequest};
use crate::http::crf::unit::{CrfUnitViewResponse, UpdateCrfUnitRequest};
use crate::state::{Caller, RequestContext, SharedAppState};

use super::{failure, tool, NoArguments, ToolDescriptor};

// ---- the domain annotations ----

const CREATE_CRF_DOMAIN_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "create_crf_domain_annotation",
    description: "Create a domain annotation on a CRF form — a named category of \
                  annotation that groups the annotations written against that form. \
                  It changes the CRF.",
};

const LIST_CRF_DOMAIN_ANNOTATIONS_BY_FORM: ToolDescriptor = ToolDescriptor {
    code: "list_crf_domain_annotations_by_form",
    description: "List the domain annotations of one CRF form — the named categories of \
                  annotation that form carries. Read-only — it changes nothing.",
};

const UPDATE_CRF_DOMAIN_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "update_crf_domain_annotation",
    description: "Change a domain annotation: its name, its description, or both. It \
                  changes the CRF.",
};

const DELETE_CRF_DOMAIN_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "delete_crf_domain_annotation",
    description: "Remove a domain annotation, and with it the annotations grouped under \
                  it. It changes the CRF.",
};

/// The arguments of the tool that records a domain annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDomainAnnotationArguments {
    /// The identifier of the CRF form the domain annotation belongs to.
    pub form_id: i64,
    /// The name of the category.
    pub name: String,
    /// What the category is for.
    pub description: String,
}

/// The arguments of the tool that lists a form's domain annotations.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDomainAnnotationsArguments {
    /// The identifier of the CRF form whose domain annotations are listed.
    pub form_id: i64,
}

/// The arguments of the tool that changes a domain annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDomainAnnotationArguments {
    /// The identifier of the domain annotation.
    pub id: i64,
    /// The new name of the category. Leave it out to keep the name.
    #[serde(default)]
    pub name: Option<String>,
    /// The new description of the category. Leave it out to keep it.
    #[serde(default)]
    pub description: Option<String>,
}

/// The arguments of the tool that removes a domain annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteDomainAnnotationArguments {
    /// The identifier of the domain annotation.
    pub id: i64,
}

/// The tool that records a domain annotation on a form.
pub fn create_crf_domain_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<CreateDomainAnnotationArguments, DomainAnnotationViewResponse, _, _>(
        CREATE_CRF_DOMAIN_ANNOTATION.code,
        CREATE_CRF_DOMAIN_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "formId": {
                    "type": "integer",
                    "description": "The identifier of the CRF form the domain annotation belongs to."
                },
                "name": {
                    "type": "string",
                    "description": "The name of the category."
                },
                "description": {
                    "type": "string",
                    "description": "What the category is for."
                }
            },
            "required": ["formId", "name", "description"]
        }),
        move |arguments: CreateDomainAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                create_crf_domain_annotation_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.form_id,
                    CreateDomainAnnotationRequest {
                        name: arguments.name,
                        description: arguments.description,
                    },
                )
                .await
                .map_err(|error| failure("recording the domain annotation", &error))
            }
        },
    )
}

/// The tool that lists a form's domain annotations.
pub fn list_crf_domain_annotations_by_form(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<ListDomainAnnotationsArguments, Vec<DomainAnnotationViewResponse>, _, _>(
        LIST_CRF_DOMAIN_ANNOTATIONS_BY_FORM.code,
        LIST_CRF_DOMAIN_ANNOTATIONS_BY_FORM.description,
        json!({
            "type": "object",
            "properties": {
                "formId": {
                    "type": "integer",
                    "description": "The identifier of the CRF form whose domain annotations are listed."
                }
            },
            "required": ["formId"]
        }),
        move |arguments: ListDomainAnnotationsArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                list_crf_domain_annotations_by_form_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.form_id,
                )
                .await
                .map(|response| response.domain_annotations)
                .map_err(|error| failure("listing the form's domain annotations", &error))
            }
        },
    )
}

/// The tool that changes a domain annotation.
pub fn update_crf_domain_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<UpdateDomainAnnotationArguments, DomainAnnotationViewResponse, _, _>(
        UPDATE_CRF_DOMAIN_ANNOTATION.code,
        UPDATE_CRF_DOMAIN_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "description": "The identifier of the domain annotation."
                },
                "name": {
                    "type": "string",
                    "description": "The new name of the category. Leave it out to keep the name."
                },
                "description": {
                    "type": "string",
                    "description": "The new description of the category. Leave it out to keep it."
                }
            },
            "required": ["id"]
        }),
        move |arguments: UpdateDomainAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_domain_annotation_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateDomainAnnotationRequest {
                        name: arguments.name,
                        description: arguments.description,
                    },
                )
                .await
                .map_err(|error| failure("changing the domain annotation", &error))
            }
        },
    )
}

/// The tool that removes a domain annotation.
pub fn delete_crf_domain_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<DeleteDomainAnnotationArguments, (), _, _>(
        DELETE_CRF_DOMAIN_ANNOTATION.code,
        DELETE_CRF_DOMAIN_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "description": "The identifier of the domain annotation."
                }
            },
            "required": ["id"]
        }),
        move |arguments: DeleteDomainAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                delete_crf_domain_annotation_impl(app_state.as_ref(), &request, arguments.id)
                    .await
                    .map_err(|error| failure("removing the domain annotation", &error))
            }
        },
    )
}

// ---- the annotations ----

const CREATE_CRF_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "create_crf_annotation",
    description: "Write an annotation against a CRF form, a CRF item, a CRF option or a \
                  CRF unit. It changes the CRF.",
};

const UPDATE_CRF_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "update_crf_annotation",
    description: "Change an annotation: its content, or whether it is assigned, or both. \
                  It changes the CRF.",
};

const DELETE_CRF_ANNOTATION: ToolDescriptor = ToolDescriptor {
    code: "delete_crf_annotation",
    description: "Remove an annotation. It changes the CRF.",
};

/// The arguments of the tool that writes an annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateAnnotationArguments {
    /// The identifier of the domain annotation the annotation is grouped under.
    pub domain_annotation_id: i64,
    /// The text of the annotation.
    pub content: String,
    /// Whether the annotation is assigned.
    pub assign: bool,
    /// What the annotation is attached to.
    pub owner: AnnotationOwner,
}

/// The arguments of the tool that changes an annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAnnotationArguments {
    /// The identifier of the annotation.
    pub id: i64,
    /// The new text of the annotation. Leave it out to keep it.
    #[serde(default)]
    pub content: Option<String>,
    /// Whether the annotation is assigned. Leave it out to keep it.
    #[serde(default)]
    pub assign: Option<bool>,
}

/// The arguments of the tool that removes an annotation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteAnnotationArguments {
    /// The identifier of the annotation.
    pub id: i64,
}

/// The tool that writes an annotation.
pub fn create_crf_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<CreateAnnotationArguments, AnnotationViewResponse, _, _>(
        CREATE_CRF_ANNOTATION.code,
        CREATE_CRF_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "domainAnnotationId": {
                    "type": "integer",
                    "description": "The identifier of the domain annotation the annotation is grouped under."
                },
                "content": {
                    "type": "string",
                    "description": "The text of the annotation."
                },
                "assign": {
                    "type": "boolean",
                    "description": "Whether the annotation is assigned."
                },
                "owner": {
                    "type": "object",
                    "description": "What the annotation is attached to.",
                    "properties": {
                        "kind": {
                            "type": "string",
                            "enum": ["form", "item", "option", "unit"],
                            "description": "The kind of CRF entity the annotation is attached to."
                        },
                        "id": {
                            "type": "integer",
                            "description": "The identifier of that CRF entity."
                        }
                    },
                    "required": ["kind", "id"]
                }
            },
            "required": ["domainAnnotationId", "content", "assign", "owner"]
        }),
        move |arguments: CreateAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                create_crf_annotation_impl(
                    app_state.as_ref(),
                    &request,
                    CreateAnnotationRequest {
                        domain_annotation_id: arguments.domain_annotation_id,
                        content: arguments.content,
                        assign: arguments.assign,
                        owner: arguments.owner,
                    },
                )
                .await
                .map_err(|error| failure("writing the annotation", &error))
            }
        },
    )
}

/// The tool that changes an annotation.
pub fn update_crf_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<UpdateAnnotationArguments, AnnotationViewResponse, _, _>(
        UPDATE_CRF_ANNOTATION.code,
        UPDATE_CRF_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "description": "The identifier of the annotation."
                },
                "content": {
                    "type": "string",
                    "description": "The new text of the annotation. Leave it out to keep it."
                },
                "assign": {
                    "type": "boolean",
                    "description": "Whether the annotation is assigned. Leave it out to keep it."
                }
            },
            "required": ["id"]
        }),
        move |arguments: UpdateAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_annotation_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateAnnotationRequest {
                        content: arguments.content,
                        assign: arguments.assign,
                    },
                )
                .await
                .map_err(|error| failure("changing the annotation", &error))
            }
        },
    )
}

/// The tool that removes an annotation.
pub fn delete_crf_annotation(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<DeleteAnnotationArguments, (), _, _>(
        DELETE_CRF_ANNOTATION.code,
        DELETE_CRF_ANNOTATION.description,
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "description": "The identifier of the annotation."
                }
            },
            "required": ["id"]
        }),
        move |arguments: DeleteAnnotationArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                delete_crf_annotation_impl(app_state.as_ref(), &request, arguments.id)
                    .await
                    .map_err(|error| failure("removing the annotation", &error))
            }
        },
    )
}

// ---- the forms ----

const LIST_CRF_FORMS_BY_VERSION: ToolDescriptor = ToolDescriptor {
    code: "list_crf_forms_by_version",
    description: "List the CRF forms of one CRF version. The version's identifier comes \
                  from `list_crf_reference_forms`, which spans every project and every \
                  version. Read-only — it changes nothing.",
};

const LIST_CRF_REFERENCE_FORMS: ToolDescriptor = ToolDescriptor {
    code: "list_crf_reference_forms",
    description: "List every CRF form that is reference material, across every project \
                  and every CRF version. Read-only — it changes nothing.",
};

const GET_CRF_FORM_DETAILS: ToolDescriptor = ToolDescriptor {
    code: "get_crf_form_details",
    description: "Read one CRF form whole: its items, their options and units, and the \
                  annotations written against the form, its items, its options and its \
                  units. Read-only — it changes nothing.",
};

/// The arguments of the tool that lists a version's forms.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListCrfFormsArguments {
    /// The identifier of the CRF version whose forms are listed.
    pub version_id: i64,
}

/// The arguments of the tool that reads one form whole.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetCrfFormDetailsArguments {
    /// The identifier of the CRF form.
    pub id: i64,
}

/// The tool that lists a CRF version's forms.
pub fn list_crf_forms_by_version(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<ListCrfFormsArguments, Vec<CrfFormViewResponse>, _, _>(
        LIST_CRF_FORMS_BY_VERSION.code,
        LIST_CRF_FORMS_BY_VERSION.description,
        json!({
            "type": "object",
            "properties": {
                "versionId": {
                    "type": "integer",
                    "description": "The identifier of the CRF version whose forms are listed."
                }
            },
            "required": ["versionId"]
        }),
        move |arguments: ListCrfFormsArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                list_crf_forms_by_version_impl(app_state.as_ref(), &request, arguments.version_id)
                    .await
                    .map(|response| response.forms)
                    .map_err(|error| failure("listing the version's forms", &error))
            }
        },
    )
}

/// The tool that lists the reference forms.
pub fn list_crf_reference_forms(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<NoArguments, Vec<CrfFormViewResponse>, _, _>(
        LIST_CRF_REFERENCE_FORMS.code,
        LIST_CRF_REFERENCE_FORMS.description,
        json!({ "type": "object", "properties": {} }),
        move |_arguments: NoArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                list_crf_reference_forms_impl(app_state.as_ref(), &request)
                    .await
                    .map(|response| response.forms)
                    .map_err(|error| failure("listing the reference forms", &error))
            }
        },
    )
}

/// The tool that reads one form whole.
pub fn get_crf_form_details(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<GetCrfFormDetailsArguments, CrfFormDetailResponse, _, _>(
        GET_CRF_FORM_DETAILS.code,
        GET_CRF_FORM_DETAILS.description,
        json!({
            "type": "object",
            "properties": {
                "id": {
                    "type": "integer",
                    "description": "The identifier of the CRF form."
                }
            },
            "required": ["id"]
        }),
        move |arguments: GetCrfFormDetailsArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                get_crf_form_details_impl(app_state.as_ref(), &request, arguments.id)
                    .await
                    .map_err(|error| failure("reading the form", &error))
            }
        },
    )
}

// ---- the "not submitted" flag ----

const SET_CRF_FORM_NOT_SUBMITTED: ToolDescriptor = ToolDescriptor {
    code: "set_crf_form_not_submitted",
    description: "Mark a CRF form as not submitted — that it was never filled in. It \
                  changes that flag and nothing else: the annotations attached to the \
                  form are left in place, and the form's code, name and order are left \
                  alone.",
};

const SET_CRF_ITEM_NOT_SUBMITTED: ToolDescriptor = ToolDescriptor {
    code: "set_crf_item_not_submitted",
    description: "Mark a CRF item as not submitted — that it was never filled in. It \
                  changes that flag and nothing else: the annotations attached to the \
                  item are left in place, and the item's code, name and order are left \
                  alone.",
};

const SET_CRF_OPTION_NOT_SUBMITTED: ToolDescriptor = ToolDescriptor {
    code: "set_crf_option_not_submitted",
    description: "Mark a CRF option as not submitted — that it was never chosen. It \
                  changes that flag and nothing else: the annotations attached to the \
                  option are left in place, and the option's value is left alone.",
};

const SET_CRF_UNIT_NOT_SUBMITTED: ToolDescriptor = ToolDescriptor {
    code: "set_crf_unit_not_submitted",
    description: "Mark a CRF unit as not submitted — that it was never filled in. It \
                  changes that flag and nothing else: the annotations attached to the \
                  unit are left in place, and the unit's value is left alone.",
};

/// The arguments of the tools that mark something as not submitted.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SetNotSubmittedArguments {
    /// The identifier of the CRF entity.
    pub id: i64,
    /// Whether the entity is marked as not submitted.
    pub not_submitted: bool,
}

/// The tool that marks a form as not submitted.
pub fn set_crf_form_not_submitted(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<SetNotSubmittedArguments, CrfFormViewResponse, _, _>(
        SET_CRF_FORM_NOT_SUBMITTED.code,
        SET_CRF_FORM_NOT_SUBMITTED.description,
        not_submitted_schema("The identifier of the CRF form."),
        move |arguments: SetNotSubmittedArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_form_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateCrfFormRequest {
                        not_submitted: Some(arguments.not_submitted),
                        ..Default::default()
                    },
                )
                .await
                .map_err(|error| failure("marking the form as not submitted", &error))
            }
        },
    )
}

/// The tool that marks an item as not submitted.
pub fn set_crf_item_not_submitted(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<SetNotSubmittedArguments, CrfItemViewResponse, _, _>(
        SET_CRF_ITEM_NOT_SUBMITTED.code,
        SET_CRF_ITEM_NOT_SUBMITTED.description,
        not_submitted_schema("The identifier of the CRF item."),
        move |arguments: SetNotSubmittedArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_item_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateCrfItemRequest {
                        not_submitted: Some(arguments.not_submitted),
                        ..Default::default()
                    },
                )
                .await
                .map_err(|error| failure("marking the item as not submitted", &error))
            }
        },
    )
}

/// The tool that marks an option as not submitted.
pub fn set_crf_option_not_submitted(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<SetNotSubmittedArguments, CrfOptionViewResponse, _, _>(
        SET_CRF_OPTION_NOT_SUBMITTED.code,
        SET_CRF_OPTION_NOT_SUBMITTED.description,
        not_submitted_schema("The identifier of the CRF option."),
        move |arguments: SetNotSubmittedArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_option_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateCrfOptionRequest {
                        not_submitted: Some(arguments.not_submitted),
                        ..Default::default()
                    },
                )
                .await
                .map_err(|error| failure("marking the option as not submitted", &error))
            }
        },
    )
}

/// The tool that marks a unit as not submitted.
pub fn set_crf_unit_not_submitted(app_state: Arc<SharedAppState>) -> ToolSpec {
    tool::<SetNotSubmittedArguments, CrfUnitViewResponse, _, _>(
        SET_CRF_UNIT_NOT_SUBMITTED.code,
        SET_CRF_UNIT_NOT_SUBMITTED.description,
        not_submitted_schema("The identifier of the CRF unit."),
        move |arguments: SetNotSubmittedArguments| {
            let app_state = Arc::clone(&app_state);
            async move {
                let request = RequestContext {
                    trace_id: app_state.trace_id_generator().client_side(),
                    caller: Caller::Agent,
                };
                update_crf_unit_impl(
                    app_state.as_ref(),
                    &request,
                    arguments.id,
                    UpdateCrfUnitRequest {
                        not_submitted: Some(arguments.not_submitted),
                        ..Default::default()
                    },
                )
                .await
                .map_err(|error| failure("marking the unit as not submitted", &error))
            }
        },
    )
}

/// The JSON schema of the tools that mark something as not submitted.
///
/// The four take the same two arguments and differ only in what they
/// name, so the schema is written once.
fn not_submitted_schema(id_description: &str) -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {
                "type": "integer",
                "description": id_description
            },
            "notSubmitted": {
                "type": "boolean",
                "description": "Whether the entity is marked as not submitted."
            }
        },
        "required": ["id", "notSubmitted"]
    })
}

// ---- the tools this module holds ----

/// Every tool this module holds: its declaration beside its body.
///
/// The two are written side by side, so the code the model calls a tool
/// by and the code the catalogue shows are the same code.
pub fn entries(app_state: Arc<SharedAppState>) -> Vec<(ToolDescriptor, ToolSpec)> {
    vec![
        (
            CREATE_CRF_DOMAIN_ANNOTATION,
            create_crf_domain_annotation(Arc::clone(&app_state)),
        ),
        (
            LIST_CRF_DOMAIN_ANNOTATIONS_BY_FORM,
            list_crf_domain_annotations_by_form(Arc::clone(&app_state)),
        ),
        (
            UPDATE_CRF_DOMAIN_ANNOTATION,
            update_crf_domain_annotation(Arc::clone(&app_state)),
        ),
        (
            DELETE_CRF_DOMAIN_ANNOTATION,
            delete_crf_domain_annotation(Arc::clone(&app_state)),
        ),
        (
            CREATE_CRF_ANNOTATION,
            create_crf_annotation(Arc::clone(&app_state)),
        ),
        (
            UPDATE_CRF_ANNOTATION,
            update_crf_annotation(Arc::clone(&app_state)),
        ),
        (
            DELETE_CRF_ANNOTATION,
            delete_crf_annotation(Arc::clone(&app_state)),
        ),
        (
            LIST_CRF_FORMS_BY_VERSION,
            list_crf_forms_by_version(Arc::clone(&app_state)),
        ),
        (
            LIST_CRF_REFERENCE_FORMS,
            list_crf_reference_forms(Arc::clone(&app_state)),
        ),
        (
            GET_CRF_FORM_DETAILS,
            get_crf_form_details(Arc::clone(&app_state)),
        ),
        (
            SET_CRF_FORM_NOT_SUBMITTED,
            set_crf_form_not_submitted(Arc::clone(&app_state)),
        ),
        (
            SET_CRF_ITEM_NOT_SUBMITTED,
            set_crf_item_not_submitted(Arc::clone(&app_state)),
        ),
        (
            SET_CRF_OPTION_NOT_SUBMITTED,
            set_crf_option_not_submitted(Arc::clone(&app_state)),
        ),
        (
            SET_CRF_UNIT_NOT_SUBMITTED,
            set_crf_unit_not_submitted(app_state),
        ),
    ]
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use logging_utils::{
        init_tracing, LogSender, LogSubmitter, LogSubmitterConfig, LoggingConfig, SubmitterError,
        TraceIdGenerator,
    };
    use serde_json::json;
    use wiremock::matchers::{body_json, method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;
    use crate::http::client::{HttpClient, MemoryStore};

    /// A sender that throws the batches away.
    #[derive(Debug)]
    struct NullSender;

    #[async_trait::async_trait]
    impl LogSender for NullSender {
        async fn send(
            &self,
            _batch_id: &str,
            _log_entries: Vec<String>,
        ) -> Result<(), SubmitterError> {
            Ok(())
        }
    }

    /// The application state, wired to a base url.
    fn app_state(base_url: &str, temp: &tempfile::TempDir) -> SharedAppState {
        let submitter = LogSubmitter::new(LogSubmitterConfig::new(
            "test".to_owned(),
            Arc::new(NullSender),
            temp.path().join("pending"),
        ))
        .expect("the submitter starts");
        let guard = init_tracing(
            &LoggingConfig {
                log_dir: temp.path().join("logs"),
                file_name_prefix: "aegis-desktop-test.log".to_owned(),
            },
            Vec::new(),
        )
        .expect("the tracing installs");
        SharedAppState::new(
            HttpClient::new(base_url.to_owned(), Arc::new(MemoryStore::default())),
            TraceIdGenerator::new(None),
            submitter,
            guard,
        )
    }

    /// The tool the model calls, by its code.
    fn tool_by_code<'a>(tools: &'a [ToolSpec], code: &str) -> &'a ToolSpec {
        tools
            .iter()
            .find(|tool| tool.name == code)
            .unwrap_or_else(|| panic!("the tool {code} is offered"))
    }

    /// The tools this module holds.
    fn all(state: Arc<SharedAppState>) -> Vec<ToolSpec> {
        entries(state)
            .into_iter()
            .map(|(_, spec)| spec)
            .collect()
    }

    /// The declarations this module holds.
    fn declarations(state: Arc<SharedAppState>) -> Vec<ToolDescriptor> {
        entries(state)
            .into_iter()
            .map(|(declaration, _)| declaration)
            .collect()
    }

    #[test]
    fn the_module_offers_the_fourteen_tools_it_describes() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let tools = all(Arc::clone(&state));

        assert_eq!(tools.len(), 14);
        assert_eq!(declarations(Arc::clone(&state)).len(), 14);
        for descriptor in declarations(Arc::clone(&state)) {
            assert!(
                tools.iter().any(|tool| tool.name == descriptor.code),
                "the catalogue names {}, which the tools do not offer",
                descriptor.code,
            );
        }
    }

    #[test]
    fn every_tool_code_is_the_command_it_wraps() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        let codes: Vec<&str> = declarations(state).iter().map(|d| d.code).collect();

        assert!(codes.contains(&"create_crf_domain_annotation"));
        assert!(codes.contains(&"list_crf_domain_annotations_by_form"));
        assert!(codes.contains(&"update_crf_domain_annotation"));
        assert!(codes.contains(&"delete_crf_domain_annotation"));
        assert!(codes.contains(&"create_crf_annotation"));
        assert!(codes.contains(&"update_crf_annotation"));
        assert!(codes.contains(&"delete_crf_annotation"));
        assert!(codes.contains(&"list_crf_forms_by_version"));
        assert!(codes.contains(&"list_crf_reference_forms"));
        assert!(codes.contains(&"get_crf_form_details"));
    }

    #[test]
    fn every_tool_says_plainly_whether_it_changes_anything() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        for descriptor in declarations(state) {
            let read_only = descriptor.description.contains("Read-only");
            let writes = descriptor.description.contains("It changes");
            assert!(
                read_only ^ writes,
                "{} does not say plainly whether it changes anything: {}",
                descriptor.code,
                descriptor.description
            );
        }
    }

    #[test]
    fn the_tools_that_mark_something_not_submitted_say_they_change_nothing_else() {
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state("http://localhost:1", &temp));

        for descriptor in declarations(state) {
            if !descriptor.code.starts_with("set_crf_") {
                continue;
            }
            assert!(
                descriptor
                    .description
                    .contains("changes that flag and nothing else"),
                "{} does not say that it changes one field: {}",
                descriptor.code,
                descriptor.description
            );
            assert!(
                descriptor
                    .description
                    .contains("annotations attached to the"),
                "{} does not say that the annotations are left in place: {}",
                descriptor.code,
                descriptor.description
            );
        }
    }

    #[tokio::test]
    async fn the_form_details_tool_reads_the_form_the_server_sends() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/crf/forms/7/details"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "form": {
                    "id": 7, "versionId": 3, "code": "DEMOG", "name": "Demographics",
                    "order": 1, "notSubmitted": false, "approved": false,
                    "reference": false,
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                },
                "formAnnotations": [],
                "items": [],
                "domainAnnotations": []
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tools = all(state);
        let output = (tool_by_code(&tools, "get_crf_form_details").handler)(json!({ "id": 7 }))
            .await
            .expect("the tool succeeds");

        assert_eq!(output["form"]["code"], "DEMOG");
    }

    #[tokio::test]
    async fn the_reference_forms_tool_reads_the_forms_the_server_sends() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/crf/reference-forms"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "forms": [{
                    "id": 7, "versionId": 3, "code": "DEMOG", "name": "Demographics",
                    "order": 1, "notSubmitted": false, "approved": false,
                    "reference": true,
                    "createdAt": "2026-01-01T00:00:00Z",
                    "updatedAt": "2026-01-01T00:00:00Z"
                }]
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tools = all(state);
        let output = (tool_by_code(&tools, "list_crf_reference_forms").handler)(json!({}))
            .await
            .expect("the tool succeeds");

        let forms = output.as_array().expect("the answer is a list");
        assert_eq!(forms.len(), 1);
        assert_eq!(forms[0]["code"], "DEMOG");
    }

    #[tokio::test]
    async fn the_annotation_tool_writes_the_owner_the_model_named() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/crf/annotations"))
            .and(body_json(json!({
                "domainAnnotationId": 4,
                "content": "a note",
                "assign": false,
                "owner": { "kind": "item", "id": 11 }
            })))
            .respond_with(ResponseTemplate::new(201).set_body_json(json!({
                "id": 1, "domainAnnotationId": 4, "content": "a note", "assign": false,
                "owner": { "kind": "item", "id": 11 },
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tools = all(state);
        let output = (tool_by_code(&tools, "create_crf_annotation").handler)(json!({
            "domainAnnotationId": 4,
            "content": "a note",
            "assign": false,
            "owner": { "kind": "item", "id": 11 }
        }))
        .await
        .expect("the tool succeeds");

        assert_eq!(output["owner"]["kind"], "item");
        assert_eq!(output["owner"]["id"], 11);
    }

    #[tokio::test]
    async fn the_form_flag_tool_sends_the_flag_and_nothing_else() {
        let server = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/crf/forms/7"))
            .and(body_json(json!({ "notSubmitted": true })))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "id": 7, "versionId": 3, "code": "DEMOG", "name": "Demographics",
                "order": 1, "notSubmitted": true, "approved": false,
                "reference": false,
                "createdAt": "2026-01-01T00:00:00Z",
                "updatedAt": "2026-01-01T00:00:00Z"
            })))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tools = all(state);
        let output = (tool_by_code(&tools, "set_crf_form_not_submitted").handler)(json!({
            "id": 7,
            "notSubmitted": true
        }))
        .await
        .expect("the tool succeeds");

        assert_eq!(output["notSubmitted"], true);
        server
            .received_requests()
            .await
            .expect("the request is recorded")
            .iter()
            .for_each(|request| {
                let sent: Value = serde_json::from_slice(&request.body).expect("the body is json");
                assert_eq!(sent.as_object().expect("an object").len(), 1, "{sent}");
            });
    }

    #[tokio::test]
    async fn a_tool_that_fails_reaches_the_model_as_a_plain_message() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/api/crf/forms/7/details"))
            .respond_with(ResponseTemplate::new(500).set_body_string("internal boom"))
            .mount(&server)
            .await;
        let temp = tempfile::tempdir().unwrap();
        let state = Arc::new(app_state(&server.uri(), &temp));

        let tools = all(state);
        let failure = (tool_by_code(&tools, "get_crf_form_details").handler)(json!({ "id": 7 }))
            .await
            .expect_err("the tool fails");

        assert_eq!(failure.message, "reading the form could not be completed");
        assert!(
            !failure.message.contains("internal boom"),
            "the transport error's detail reached the model: {}",
            failure.message
        );
    }
}
