use super::*;
use identity::{Id, Secret};

#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Create {
    name: String,
}
#[derive(Serialize, ToSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CallerRole {
    Manager,
    Contributor,
    Viewer,
    Read,
    #[serde(skip)]
    Ingest,
}
impl From<Role> for CallerRole {
    fn from(role: Role) -> Self {
        match role {
            Role::Manager => Self::Manager,
            Role::Contributor => Self::Contributor,
            Role::Viewer => Self::Viewer,
            Role::Read => Self::Read,
            Role::Ingest => Self::Ingest,
        }
    }
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Operation {
    role: CallerRole,
    id: Uuid,
    name: String,
    pub archived: bool,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Member {
    id: Uuid,
    #[schema(pattern = "^(manager|contributor|viewer)$")]
    role: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Assign {
    #[schema(pattern = "^(manager|contributor|viewer)$")]
    role: String,
}
#[derive(Deserialize, ToSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Issue {
    #[schema(pattern = "^(read|ingest)$")]
    capability: String,
    #[schema(minimum = 1, maximum = 30)]
    days: i32,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Token {
    id: Uuid,
    #[schema(pattern = "^(read|ingest)$")]
    capability: String,
    expires: String,
}
#[derive(Serialize, ToSchema)]
pub(crate) struct Entry {
    id: Uuid,
    offline: bool,
    actor: Option<Uuid>,
    target: Option<Uuid>,
    action: String,
    success: bool,
    recorded_at: String,
    request_id: Uuid,
}

pub(crate) struct Access {
    pub tx: Tx,
    pub actor: Uuid,
    pub role: Role,
    pub operation: Operation,
}
fn member_role(value: &str) -> Result<Role> {
    match value {
        "manager" => Ok(Role::Manager),
        "contributor" => Ok(Role::Contributor),
        "viewer" => Ok(Role::Viewer),
        _ => Err(Error::Invalid),
    }
}

impl Context {
    fn operation_id(&self) -> Result<Uuid> {
        self.op.ok_or(Error::Invalid)
    }
    fn cursor(&self) -> Result<Option<Uuid>> {
        self.after
            .as_ref()
            .map(|s| Uuid::parse_str(s).map_err(|_| Error::Invalid))
            .transpose()
    }

    pub(crate) async fn authorize(&self, action: Action) -> Result<Access> {
        let id = self.operation_id()?;
        let mut tx = self.begin(Some(id)).await?;
        let hash = bearer(&self.headers)?;
        // A nonmember cannot lock an operation or leave identifiers in its audit.
        if self.principal(&mut tx, &hash).await?.1.is_none() {
            sqlx::query("SELECT set_config('muninn.operation_id','',true)")
                .execute(&mut *tx)
                .await?;
            let user = self.account(&mut tx).await?;
            return self
                .reject(tx, Some(user.id), "access", Error::Denied)
                .await;
        }
        // Serialize role and archive changes. Shared reads hold authorization until commit.
        let exclusive = matches!(
            action,
            Action::Manage | Action::Issue | Action::Revoke | Action::Archive | Action::Reopen
        );
        let query = if exclusive {
            "SELECT name,archived FROM core.operations WHERE operation_id=core.scope() FOR UPDATE"
        } else {
            "SELECT name,archived FROM core.operations WHERE operation_id=core.scope() FOR SHARE"
        };
        let record = sqlx::query_as::<_, (String, bool)>(query)
            .fetch_optional(&mut *tx)
            .await?;
        let (actor, role) = self.principal(&mut tx, &hash).await?;
        let role = role.ok_or(Error::Denied)?;
        let (name, archived) = record.ok_or(Error::Denied)?;
        if !role.allows(action, archived) {
            return self.reject(tx, Some(actor), "access", Error::Denied).await;
        }
        Ok(Access {
            tx,
            actor,
            role,
            operation: Operation {
                id,
                name,
                archived,
                role: role.into(),
            },
        })
    }
    pub(crate) async fn principal(&self, tx: &mut Tx, hash: &[u8]) -> Result<(Uuid, Option<Role>)> {
        let (actor, role) = match self.account(tx).await {
            Ok(a) => {
                let role = sqlx::query_scalar::<_, String>(
                    "SELECT role FROM core.members WHERE operation_id=core.scope()
                    AND account=$1 AND NOT revoked",
                )
                .bind(a.id)
                .fetch_optional(&mut **tx)
                .await?;
                (a.id, role.as_deref().map(member_role).transpose()?)
            }
            Err(Error::Unauthorized) => {
                let token=sqlx::query_as::<_,(Uuid,String)>("SELECT t.id,t.capability FROM core.tokens t
                    JOIN core.members m ON (m.operation_id,m.account)=(t.operation_id,t.issuer)
                    JOIN core.accounts a ON a.id=t.issuer AND a.generation=t.generation
                    WHERE t.operation_id=core.scope() AND t.digest=$1 AND NOT t.revoked
                    AND NOT m.revoked AND m.role='manager' AND t.expires>clock_timestamp() FOR SHARE OF a")
                    .bind(hash).fetch_optional(&mut **tx).await?.ok_or(Error::Unauthorized)?;
                (
                    token.0,
                    Some(if token.1 == "read" {
                        Role::Read
                    } else {
                        Role::Ingest
                    }),
                )
            }
            Err(e) => return Err(e),
        };
        Ok((actor, role))
    }
    pub async fn create(self, body: Create) -> Result<Operation> {
        let id = Uuid::now_v7();
        let mut tx = self.begin(Some(id)).await?;
        let a = self.account(&mut tx).await?;
        if !a.create {
            return Err(Error::Denied);
        }
        if body.name.trim().is_empty() || body.name.len() > 128 || body.name.contains('\0') {
            return Err(Error::Invalid);
        }
        sqlx::query(
            "INSERT INTO core.operations(operation_id,name,creator,created_at)
            VALUES(core.scope(),$1,$2,clock_timestamp())",
        )
        .bind(&body.name)
        .bind(a.id)
        .execute(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO core.members VALUES(core.scope(),$1,'manager',false)")
            .bind(a.id)
            .execute(&mut *tx)
            .await?;
        self.audit(&mut tx, Some(a.id), Some(id), "create", true)
            .await?;
        tx.commit().await?;
        Ok(Operation {
            id,
            name: body.name,
            archived: false,
            role: CallerRole::Manager,
        })
    }
    pub async fn list(self, _: ()) -> Result<Vec<Operation>> {
        let mut tx = self.begin(None).await?;
        let a = self.account(&mut tx).await?;
        sqlx::query("SELECT set_config('muninn.user_id',$1,true)")
            .bind(a.id.to_string())
            .execute(&mut *tx)
            .await?;
        let rows = sqlx::query_as::<_, (Uuid, String, bool, String)>(
            "SELECT o.operation_id,o.name,o.archived,m.role FROM core.members m
            JOIN core.operations o USING(operation_id) WHERE m.account=$1 AND NOT m.revoked
            AND m.operation_id>$2 ORDER BY m.operation_id LIMIT 50",
        )
        .bind(a.id)
        .bind(self.cursor()?.unwrap_or_default())
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        rows.into_iter()
            .map(|(id, name, archived, role)| {
                Ok(Operation {
                    id,
                    name,
                    archived,
                    role: member_role(&role)?.into(),
                })
            })
            .collect()
    }
    pub async fn detail(self, _: ()) -> Result<Operation> {
        let access = self.authorize(Action::Read).await?;
        access.tx.commit().await?;
        Ok(access.operation)
    }
    pub async fn archive(self, _: ()) -> Result<Id> {
        self.transition(true).await
    }
    pub async fn reopen(self, _: ()) -> Result<Id> {
        self.transition(false).await
    }
    async fn transition(&self, archive: bool) -> Result<Id> {
        let mut a = self
            .authorize(if archive {
                Action::Archive
            } else {
                Action::Reopen
            })
            .await?;
        sqlx::query("UPDATE core.operations SET archived=$1 WHERE operation_id=core.scope()")
            .bind(archive)
            .execute(&mut *a.tx)
            .await?;
        self.finish(
            a,
            self.operation_id()?,
            if archive { "archive" } else { "reopen" },
        )
        .await
    }
    async fn finish(&self, mut a: Access, id: Uuid, action: &'static str) -> Result<Id> {
        self.audit(&mut a.tx, Some(a.actor), Some(id), action, true)
            .await?;
        a.tx.commit().await?;
        Ok(Id { id })
    }
    pub async fn members(self, _: ()) -> Result<Vec<Member>> {
        let mut a = self.authorize(Action::Members).await?;
        let rows=sqlx::query_as::<_,(Uuid,String)>("SELECT account,role FROM core.members
            WHERE operation_id=core.scope() AND NOT revoked AND account>$1 ORDER BY account LIMIT 50")
            .bind(self.cursor()?.unwrap_or_default()).fetch_all(&mut *a.tx).await?;
        a.tx.commit().await?;
        Ok(rows
            .into_iter()
            .map(|(id, role)| Member { id, role })
            .collect())
    }
    pub async fn assign(self, body: Assign) -> Result<Id> {
        member_role(&body.role)?;
        self.membership(Some(body.role)).await
    }
    pub async fn remove(self, _: ()) -> Result<Id> {
        self.membership(None).await
    }
    async fn membership(&self, role: Option<String>) -> Result<Id> {
        let id = self.target.ok_or(Error::Invalid)?;
        let mut a = self
            .authorize(if role.is_some() {
                Action::Manage
            } else {
                Action::Revoke
            })
            .await?;
        let old = sqlx::query_scalar::<_, String>(
            "SELECT role FROM core.members WHERE
            operation_id=core.scope() AND account=$1 AND NOT revoked",
        )
        .bind(id)
        .fetch_optional(&mut *a.tx)
        .await?;
        if old.as_deref() == Some("manager") && role.as_deref() != Some("manager") {
            let other = sqlx::query_scalar::<_, bool>(
                "SELECT EXISTS(SELECT FROM core.members WHERE operation_id=core.scope()
                AND account<>$1 AND role='manager' AND NOT revoked)",
            )
            .bind(id)
            .fetch_one(&mut *a.tx)
            .await?;
            if !other {
                return self
                    .reject(a.tx, Some(a.actor), "final_manager", Error::Conflict)
                    .await;
            }
            sqlx::query("UPDATE core.tokens SET revoked=true WHERE operation_id=core.scope() AND issuer=$1 AND NOT revoked")
                .bind(id).execute(&mut *a.tx).await?;
        }
        let action = if let Some(role) = role {
            let changed=sqlx::query("INSERT INTO core.members(operation_id,account,role)
                SELECT core.scope(),id,$2 FROM core.accounts WHERE id=$1 AND password_hash IS NOT NULL
                ON CONFLICT(operation_id,account) DO UPDATE SET role=EXCLUDED.role,revoked=false")
                .bind(id).bind(&role).execute(&mut *a.tx).await?;
            if changed.rows_affected() != 1 {
                return Err(Error::Invalid);
            }
            match role.as_str() {
                "manager" => "grant_manager",
                "contributor" => "grant_contributor",
                _ => "grant_viewer",
            }
        } else {
            if old.is_none() {
                return Err(Error::Invalid);
            }
            sqlx::query("UPDATE core.members SET revoked=true WHERE operation_id=core.scope() AND account=$1")
            .bind(id).execute(&mut *a.tx).await?;
            "remove_member"
        };
        self.finish(a, id, action).await
    }
    pub async fn mint(self, body: Issue) -> Result<Secret> {
        let mut a = self.authorize(Action::Issue).await?;
        if !(1..=30).contains(&body.days) || !matches!(body.capability.as_str(), "ingest" | "read")
        {
            return Err(Error::Invalid);
        }
        let id = Uuid::now_v7();
        let (secret, hash) = issue()?;
        sqlx::query(
            "INSERT INTO core.tokens(operation_id,id,issuer,generation,capability,digest,expires)
          SELECT core.scope(),$1,id,generation,$3,$4,clock_timestamp()+make_interval(days=>$5)
          FROM core.accounts WHERE id=$2",
        )
        .bind(id)
        .bind(a.actor)
        .bind(body.capability)
        .bind(hash)
        .bind(body.days)
        .execute(&mut *a.tx)
        .await?;
        self.finish(a, id, "issue_token").await?;
        Ok(Secret { id, secret })
    }
    pub async fn rotate(self, _: ()) -> Result<Secret> {
        let mut access = self.authorize(Action::Issue).await?;
        let id = self.target.ok_or(Error::Invalid)?;
        let (secret, hash) = issue()?;
        let result=sqlx::query("UPDATE core.tokens t SET digest=$1 FROM core.accounts a
            WHERE t.operation_id=core.scope() AND t.id=$2 AND t.issuer=a.id AND a.generation=t.generation
              AND NOT t.revoked AND t.expires>clock_timestamp()")
            .bind(hash).bind(id).execute(&mut *access.tx).await?;
        if result.rows_affected() != 1 {
            return Err(Error::Invalid);
        }
        self.finish(access, id, "rotate_token").await?;
        Ok(Secret { id, secret })
    }
    pub async fn tokens(self, _: ()) -> Result<Vec<Token>> {
        let mut a = self.authorize(Action::ListTokens).await?;
        let rows=sqlx::query_as::<_,(Uuid,String,String)>("SELECT t.id,t.capability,t.expires::text FROM core.tokens t
            JOIN core.accounts a ON a.id=t.issuer AND a.generation=t.generation
            WHERE t.operation_id=core.scope() AND NOT t.revoked AND t.expires>clock_timestamp() AND t.id>$1 ORDER BY t.id LIMIT 50")
            .bind(self.cursor()?.unwrap_or_default()).fetch_all(&mut *a.tx).await?;
        a.tx.commit().await?;
        Ok(rows
            .into_iter()
            .map(|(id, capability, expires)| Token {
                id,
                capability,
                expires,
            })
            .collect())
    }
    pub async fn revoke(self, _: ()) -> Result<Id> {
        let id = self.target.ok_or(Error::Invalid)?;
        let mut a = self.authorize(Action::Revoke).await?;
        let result = sqlx::query(
            "UPDATE core.tokens SET revoked=true WHERE operation_id=core.scope() AND id=$1",
        )
        .bind(id)
        .execute(&mut *a.tx)
        .await?;
        if result.rows_affected() != 1 {
            return Err(Error::Invalid);
        }
        self.finish(a, id, "revoke_token").await
    }
    pub async fn history(self, _: ()) -> Result<Vec<Entry>> {
        let mut tx = if self.op.is_some() {
            self.authorize(Action::Audit).await?.tx
        } else {
            let mut tx = self.begin(None).await?;
            let user = self.account(&mut tx).await?;
            if !user.admin {
                return self.reject(tx, Some(user.id), "audit", Error::Denied).await;
            }
            tx
        };
        let after = self.cursor()?.unwrap_or_else(Uuid::max);
        let rows=sqlx::query_as::<_,(Uuid,bool,Option<Uuid>,Option<Uuid>,String,bool,String,Uuid)>(
            "SELECT id,offline,actor,target,action,success,recorded_at::text,request_id FROM core.audit
             WHERE (operation_id=$1 OR ($1 IS NULL AND operation_id IS NULL)) AND id<$2 ORDER BY id DESC LIMIT 50")
            .bind(self.op).bind(after).fetch_all(&mut *tx).await?;
        tx.commit().await?;
        Ok(rows
            .into_iter()
            .map(
                |(id, offline, actor, target, action, success, recorded_at, request_id)| Entry {
                    id,
                    offline,
                    actor,
                    target,
                    action,
                    success,
                    recorded_at,
                    request_id,
                },
            )
            .collect())
    }
}
