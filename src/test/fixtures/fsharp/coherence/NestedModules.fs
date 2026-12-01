// Twenty functions that the author already grouped into four named modules.
module NestedModules

module Intermediate =
    let proceed body = respond 100 body
    let switching body = respond 101 body
    let processing body = respond 102 body
    let early body = respond 103 body

module Successful =
    let ok body = respond 104 body
    let created body = respond 105 body
    let accepted body = respond 106 body
    let noContent body = respond 107 body
    let partial body = respond 108 body

module RequestErrors =
    let badRequest body = respond 109 body
    let unauthorized body = respond 110 body
    let forbidden body = respond 111 body
    let notFound body = respond 112 body
    let conflict body = respond 113 body
    let gone body = respond 114 body

module ServerErrors =
    let internalError body = respond 115 body
    let notImplemented body = respond 116 body
    let badGateway body = respond 117 body
    let unavailable body = respond 118 body
    let gatewayTimeout body = respond 119 body
